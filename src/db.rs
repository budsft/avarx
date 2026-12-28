use std::{
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::Duration,
};

use sqlx::{
    Sqlite, SqlitePool, Transaction,
    migrate::Migrator,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use tokio::{fs, io::AsyncWriteExt};

use crate::error::{Error, Result};

static MIGRATIONS: Migrator = sqlx::migrate!("./migrations");

/// SQLite in WAL mode. Reads share a pool; writes queue for one connection, so
/// two writers never compete for the lock.
#[derive(Clone)]
pub struct Db {
    pub read: SqlitePool,
    writer: SqlitePool,
}

impl Db {
    pub async fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .await
                .map_err(|error| Error::internal("could not create the data directory", error))?;
            if let Err(error) = keep_out_of_git(parent).await {
                tracing::warn!(%error, "the data directory could not be kept out of git");
            }
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let writer = SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(20))
            .connect_with(options.clone())
            .await?;
        if let Some(version) = next_migration(&writer).await? {
            let copy = path.with_file_name(format!("avarx-before-{version}.db"));
            copy_to(&writer, path, &copy).await.map_err(|error| {
                Error::internal("the database was not updated, because it could not be copied", error)
            })?;
            tracing::info!(copy = %copy.display(), "the database is updated; this is how it was before");
        }
        MIGRATIONS.run(&writer).await?;
        let read = SqlitePoolOptions::new()
            .min_connections(1)
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(6))
            .connect_with(options)
            .await?;
        Ok(Self { read, writer })
    }

    /// Starts a write transaction. It rolls back unless committed.
    pub async fn write(&self) -> Result<Transaction<'static, Sqlite>> {
        Ok(self.writer.begin_with("BEGIN IMMEDIATE").await?)
    }

    /// Closes every connection, which empties the write-ahead log.
    pub async fn close(&self) {
        self.read.close().await;
        self.writer.close().await;
    }

    pub async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.read).await?;
        Ok(())
    }
}

/// The first change that a database with data in it still has to go through.
async fn next_migration(pool: &SqlitePool) -> Result<Option<i64>> {
    let is_new: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = '_sqlx_migrations')",
    )
    .fetch_one(pool)
    .await?;
    if is_new {
        return Ok(None);
    }
    let last: Option<i64> =
        sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations").fetch_one(pool).await?;
    // Without one, the very first start was interrupted, and there is no data yet.
    let Some(last) = last else { return Ok(None) };
    Ok(MIGRATIONS.iter().map(|migration| migration.version).find(|version| *version > last))
}

/// Copies the database of an Avarx into a file. The Avarx may be running.
pub async fn back_up(database: &Path, to: &Path) -> io::Result<()> {
    let database = fs::canonicalize(database).await?;
    if fs::canonicalize(to).await.is_ok_and(|to| to == database) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "a backup needs a file of its own"));
    }
    let options = SqliteConnectOptions::new().filename(&database).busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .map_err(io::Error::other)?;
    let result = copy_to(&pool, &database, to).await;
    pool.close().await;
    result
}

/// SQLite writes the copy, because what is new may still be in the write-ahead
/// log. It gets its name when it is complete, and only then replaces an older one.
async fn copy_to(pool: &SqlitePool, database: &Path, to: &Path) -> io::Result<()> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let name = part.to_str().ok_or_else(|| {
        io::Error::new(ErrorKind::InvalidInput, "the name of the file has to be valid Unicode")
    })?;
    // Left behind if a copy was interrupted, and SQLite writes over nothing.
    match fs::remove_file(&part).await {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let written = async {
        sqlx::query("VACUUM INTO ?1").bind(name).execute(pool).await.map_err(io::Error::other)?;
        // Whoever may not read the database may not read its copy.
        fs::set_permissions(&part, fs::metadata(database).await?.permissions()).await?;
        fs::OpenOptions::new().write(true).open(&part).await?.sync_all().await?;
        fs::rename(&part, to).await
    }
    .await;
    if written.is_err() {
        let _ = fs::remove_file(&part).await;
    }
    written
}

/// Accounts and private pages lie in this folder, and people start Avarx inside
/// of repositories. So it tells git by itself to leave out all that is in it.
async fn keep_out_of_git(folder: &Path) -> io::Result<()> {
    let file = fs::OpenOptions::new().write(true).create_new(true).open(folder.join(".gitignore")).await;
    match file {
        Ok(mut file) => {
            file.write_all(b"*\n").await?;
            file.flush().await
        }
        // Somebody has their own rules for it.
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_data_folder_stays_out_of_git() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("data");
        let open = async || Db::open(&folder.join("test.db")).await.unwrap().close().await;
        let rules = || std::fs::read_to_string(folder.join(".gitignore")).unwrap();
        open().await;
        assert_eq!(rules(), "*\n");
        std::fs::write(folder.join(".gitignore"), "mine").unwrap();
        open().await;
        assert_eq!(rules(), "mine");
    }

    async fn titles(path: &Path) -> Vec<String> {
        let options = SqliteConnectOptions::new().filename(path);
        let pool = SqlitePool::connect_with(options).await.unwrap();
        let titles = sqlx::query_scalar("SELECT subject FROM activity ORDER BY id").fetch_all(&pool);
        let titles = titles.await.unwrap();
        pool.close().await;
        titles
    }

    /// A database as it was before a migration, with something in it.
    async fn before(version: i64, path: &Path, rows: &'static str) {
        let old = MIGRATIONS.iter().filter(|migration| migration.version < version).cloned().collect();
        let options = SqliteConnectOptions::new().filename(path).create_if_missing(true);
        let pool = SqlitePool::connect_with(options).await.unwrap();
        Migrator::with_migrations(old).run(&pool).await.unwrap();
        sqlx::raw_sql(rows).execute(&pool).await.unwrap();
        pool.close().await;
    }

    #[tokio::test]
    async fn an_update_keeps_a_copy_of_how_the_database_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("avarx.db");
        let copy = dir.path().join("avarx-before-3.db");
        before(
            3,
            &path,
            "INSERT INTO workspaces(id, name, created_at) VALUES (1, 'Home', 0);
             INSERT INTO projects(id, workspace_id, slug, name, created_at, updated_at)
             VALUES (1, 1, 'boat', 'Boat', 0, 0);
             INSERT INTO pages(id, project_id, slug, title, sensitive, created_at, updated_at)
             VALUES (1, 1, 'a', 'Contracts', 1, 0, 0), (2, 1, 'b', 'Deployment', 0, 0, 0);
             INSERT INTO page_versions(page_id, title, body, at) VALUES (1, 'Sale', '', 0);
             INSERT INTO activity(workspace_id, project_id, action, subject, at)
             VALUES (1, 1, 'wrote', 'Sale', 0), (1, 1, 'wrote', 'Contracts', 0),
                    (1, 1, 'wrote', 'Deployment', 0), (1, 1, 'added-plan', 'Sale', 0);",
        )
        .await;

        Db::open(&path).await.unwrap().close().await;
        let hidden = "a sensitive page";
        assert_eq!(titles(&path).await, [hidden, hidden, "Deployment", "Sale"]);
        assert_eq!(titles(&copy).await, ["Sale", "Contracts", "Deployment", "Sale"]);

        // Without anything to update, a start leaves no copies.
        std::fs::remove_file(&copy).unwrap();
        Db::open(&path).await.unwrap().close().await;
        assert!(!copy.exists());
    }

    #[tokio::test]
    async fn plans_become_tasks_and_lose_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("avarx.db");
        before(
            6,
            &path,
            "INSERT INTO workspaces(id, name, created_at) VALUES (1, 'Home', 0);
             INSERT INTO users(id, username, password_hash, created_at, updated_at)
             VALUES (1, 'vera', '', 0, 0);
             INSERT INTO projects(id, workspace_id, slug, name, created_at, updated_at)
             VALUES (1, 1, 'boat', 'Boat', 0, 0), (2, 1, 'car', 'Car', 0, 0);
             INSERT INTO plans(id, project_id, title, body, state, created_at, updated_at, updated_by,
                               finished_at, drafted_via)
             VALUES (3, 1, 'Remember', 'Why.' || char(10) || char(10) || '- [ ] Test' || char(10)
                                    || '- [ ] Test it' || char(10) || '- [ ] Ship', 'doing', 1, 2, 1, NULL, ''),
                    (5, 1, 'Drafted', '- [ ] One', 'draft', 1, 4, 1, NULL, 'Claude'),
                    (6, 1, 'Ready', '', 'ready', 1, 5, 1, NULL, ''),
                    (7, 1, 'Finished', '- [ ] One', 'done', 1, 6, 1, 9, '');
             INSERT INTO steps(plan_id, position, text, state, note, updated_at, updated_by, updated_via)
             VALUES (3, 0, 'Test', 'done', '', 10, 1, ''),
                    (3, 1, 'Test it', 'blocked', 'No' || char(10) || 'key.', 11, 1, 'Claude'),
                    (3, 2, 'Ship', 'todo', '', NULL, NULL, ''),
                    (5, 0, 'One', 'todo', '', NULL, NULL, ''),
                    (7, 0, 'One', 'done', '', 8, 1, 'Codex');
             INSERT INTO plan_notes(plan_id, text, at, user_id) VALUES (3, 'Mona has the key.', 12, 1);
             INSERT INTO suggestions(workspace_id, project_id, target, title, body, every, created_at)
             VALUES (1, 1, 'plan', 'Night', '', 'asked', 0), (1, 1, 'rules', 'Rules', '', 'asked', 0);
             INSERT INTO activity(workspace_id, project_id, action, subject, at)
             VALUES (1, 1, 'added-plan', 'Remember', 0), (1, 1, 'finished-steps', 'Remember', 0),
                    (1, 1, 'finished-plan', 'Finished', 0);",
        )
        .await;

        let db = Db::open(&path).await.unwrap();
        type Row = (i64, String, String, String, i64, String);
        let tasks: Vec<Row> = sqlx::query_as(
            "SELECT number, body, state, written_via, updated_at, updated_via FROM tasks ORDER BY number",
        )
        .fetch_all(&db.read)
        .await
        .unwrap();
        let begun = "Why.\n\n- [x] Test\n- [ ] Test it\n- [ ] Ship\n\nNotes:\n\n- Test it: No key.\n\
                     - Mona has the key.";
        let task = |number, body: &str, state: &str, written: &str, at, updated: &str| {
            (number, body.into(), state.into(), written.into(), at, updated.into())
        };
        let expected: [Row; 4] = [
            task(3, begun, "doing", "", 11, "Claude"),
            task(5, "- [ ] One", "open", "Claude", 4, "Claude"),
            task(6, "", "open", "", 5, ""),
            task(7, "- [x] One", "done", "", 9, "Codex"),
        ];
        assert_eq!(tasks, expected);
        // The next task of a project gets a number that no plan had.
        let numbers: Vec<i64> = sqlx::query_scalar("SELECT tasks FROM projects ORDER BY id")
            .fetch_all(&db.read)
            .await
            .unwrap();
        assert_eq!(numbers, [7, 0]);
        let left: Vec<String> =
            sqlx::query_scalar("SELECT action FROM activity UNION ALL SELECT target FROM suggestions")
                .fetch_all(&db.read)
                .await
                .unwrap();
        assert_eq!(left, ["added-task", "finished-task", "rules"]);
        db.close().await;
    }

    #[tokio::test]
    async fn a_backup_has_what_a_running_server_just_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let (path, backup) = (dir.path().join("avarx.db"), dir.path().join("backup.db"));
        let db = Db::open(&path).await.unwrap();
        for name in ["One", "Two"] {
            let mut tx = db.write().await.unwrap();
            sqlx::query("INSERT INTO workspaces(name, created_at) VALUES (?1, 0)")
                .bind(name)
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            // The second one replaces the first.
            back_up(&path, &backup).await.unwrap();
        }
        assert!(back_up(&path, &path).await.is_err(), "it would replace the database");
        assert!(back_up(&dir.path().join("none.db"), &backup).await.is_err());
        db.close().await;

        let copy = Db::open(&backup).await.unwrap();
        let names: Vec<String> =
            sqlx::query_scalar("SELECT name FROM workspaces").fetch_all(&copy.read).await.unwrap();
        assert_eq!(names, ["One", "Two"]);
        copy.close().await;
        let mut files: Vec<_> =
            std::fs::read_dir(dir.path()).unwrap().map(|file| file.unwrap().file_name()).collect();
        files.sort();
        assert_eq!(files, [".gitignore", "avarx.db", "backup.db"]);
    }
}

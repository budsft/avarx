use std::{
    io::{self, ErrorKind},
    path::Path,
    time::Duration,
};

use sqlx::{
    Sqlite, SqlitePool, Transaction,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use tokio::{fs, io::AsyncWriteExt};

use crate::error::{Error, Result};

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
        sqlx::migrate!("./migrations").run(&writer).await?;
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
}

//! Projects, and how an AI's folder or repository leads to one.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    state::App,
};

#[derive(Debug, Clone, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub repo_url: String,
    pub commit_id: String,
    pub scanned_at: Option<i64>,
    pub created_at: i64,
}

/// A project as a card on the front page.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct ProjectCard {
    #[serde(flatten)]
    pub project: Project,
    pub files: i64,
    pub described: i64,
    /// Described files that have changed since.
    pub stale: i64,
    pub links: i64,
    pub pages: i64,
    pub open_plans: i64,
    pub last_activity_at: Option<i64>,
    /// The map in small: `[x, y, radius, tone, state]` for each file, where the
    /// state is 0 for not described, 1 for described and 2 for changed since.
    pub sketch: Vec<(f32, f32, f32, i64, u8)>,
}

/// What an AI knows about where it is.
#[derive(Debug, Default, Clone, Copy)]
pub struct Whereabouts<'a> {
    pub project: Option<&'a str>,
    pub repo: Option<&'a str>,
    pub folder: Option<&'a str>,
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectChange {
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub repo_url: String,
}

/// More dots than this only make a small picture darker.
const SKETCH_FILES: i64 = 420;

const COLUMNS: &str = "id, slug, name, summary, repo_url, commit_id, scanned_at, created_at";

pub async fn find(app: &App, caller: &Caller, slug: &str) -> Result<Project> {
    sqlx::query_as(
        "SELECT id, slug, name, summary, repo_url, commit_id, scanned_at, created_at
           FROM projects WHERE workspace_id = ?1 AND slug = ?2",
    )
    .bind(caller.workspace_id)
    .bind(slug)
    .fetch_optional(&app.db.read)
    .await?
    .ok_or_else(|| Error::not_found("unknown_project", format!("there is no project {slug:?}")))
}

pub async fn list(app: &App, caller: &Caller) -> Result<Vec<Project>> {
    Ok(sqlx::query_as(
        "SELECT id, slug, name, summary, repo_url, commit_id, scanned_at, created_at
           FROM projects WHERE workspace_id = ?1 ORDER BY name COLLATE NOCASE",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?)
}

pub async fn cards(app: &App, caller: &Caller) -> Result<Vec<ProjectCard>> {
    let mut cards = Vec::new();
    for project in list(app, caller).await? {
        let (files, described, stale): (i64, i64, i64) = sqlx::query_as(
            "SELECT COUNT(*), COUNT(described_at),
                    COALESCE(SUM(described_at IS NOT NULL AND described_hash <> hash), 0)
               FROM nodes WHERE project_id = ?1 AND kind = 'file'",
        )
        .bind(project.id)
        .fetch_one(&app.db.read)
        .await?;
        let (links, pages, open_plans, last_activity_at): (i64, i64, i64, Option<i64>) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM links WHERE project_id = ?1),
                    (SELECT COUNT(*) FROM pages WHERE project_id = ?1),
                    (SELECT COUNT(*) FROM plans WHERE project_id = ?1 AND state IN ('ready', 'doing')),
                    (SELECT MAX(at) FROM activity WHERE project_id = ?1)",
        )
        .bind(project.id)
        .fetch_one(&app.db.read)
        .await?;
        let sketch: Vec<(f64, f64, f64, i64, i64)> = sqlx::query_as(
            "SELECT n.x, n.y, n.r, COALESCE(r.tone, 0),
                    CASE WHEN n.described_at IS NULL THEN 0 WHEN n.described_hash = n.hash THEN 1 ELSE 2 END
               FROM nodes n LEFT JOIN regions r ON r.id = n.region_id
              WHERE n.project_id = ?1 AND n.kind = 'file' ORDER BY n.r DESC LIMIT ?2",
        )
        .bind(project.id)
        .bind(SKETCH_FILES)
        .fetch_all(&app.db.read)
        .await?;
        let sketch = sketch
            .into_iter()
            .map(|(x, y, r, tone, state)| (x as f32, y as f32, r as f32, tone, state as u8))
            .collect();
        cards.push(ProjectCard {
            project,
            files,
            described,
            stale,
            links,
            pages,
            open_plans,
            last_activity_at,
            sketch,
        });
    }
    Ok(cards)
}

/// The project an AI is working in: by name, by the folder this person keeps it
/// in, or by its repository. What was learned on the way is remembered.
pub async fn recognise(
    app: &App,
    caller: &Caller,
    whereabouts: &Whereabouts<'_>,
) -> Result<Option<Project>> {
    if let Some(named) = whereabouts.project.map(str::trim).filter(|named| !named.is_empty()) {
        let all = list(app, caller).await?;
        return match all.iter().find(|one| one.slug == named || one.name.eq_ignore_ascii_case(named)) {
            Some(project) => Ok(Some(project.clone())),
            None => {
                let known: Vec<_> = all.iter().map(|project| project.slug.as_str()).collect();
                Err(Error::not_found(
                    "unknown_project",
                    format!("there is no project {named:?}; there are: {}", known.join(", ")),
                ))
            }
        };
    }
    let folder = whereabouts.folder.and_then(tidy_folder);
    let repo = whereabouts.repo.and_then(parse_repo);

    let mut found = None;
    if let Some(folder) = &folder {
        let known: Vec<(i64, String)> = sqlx::query_as(
            "SELECT f.project_id, f.path FROM folders f JOIN projects p ON p.id = f.project_id
              WHERE f.user_id = ?1 AND p.workspace_id = ?2",
        )
        .bind(caller.user_id)
        .bind(caller.workspace_id)
        .fetch_all(&app.db.read)
        .await?;
        found = known
            .into_iter()
            .filter(|(_, path)| is_inside(folder, path))
            .max_by_key(|(_, path)| path.len())
            .map(|(id, path)| (id, Some(path)));
    }
    if found.is_none()
        && let Some(repo) = &repo
    {
        let id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM projects WHERE workspace_id = ?1 AND repo_key = ?2 ORDER BY updated_at DESC",
        )
        .bind(caller.workspace_id)
        .bind(&repo.key)
        .fetch_optional(&app.db.read)
        .await?;
        found = id.map(|id| (id, folder.clone()));
    }
    let Some((id, folder)) = found else { return Ok(None) };

    if caller.must_write().is_ok() {
        let mut tx = app.db.write().await?;
        if let Some(folder) = &folder {
            remember_folder(&mut tx, caller, id, folder).await?;
        }
        if let Some(repo) = &repo {
            sqlx::query(
                "UPDATE projects SET repo_url = ?1, repo_key = ?2 WHERE id = ?3 AND repo_key IS NULL",
            )
            .bind(&repo.url)
            .bind(&repo.key)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
    }
    let project =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {COLUMNS} FROM projects WHERE id = ?1")))
            .bind(id)
            .fetch_one(&app.db.read)
            .await?;
    Ok(Some(project))
}

/// Adds a project under its name, or under that of its folder or repository.
pub async fn add(
    app: &App,
    caller: &Caller,
    name: Option<&str>,
    summary: &str,
    whereabouts: &Whereabouts<'_>,
) -> Result<Project> {
    caller.must_write()?;
    let folder = whereabouts.folder.and_then(tidy_folder);
    let repo = whereabouts.repo.and_then(parse_repo);
    let last = |path: &str| path.rsplit('/').next().map(ToOwned::to_owned);
    let name = name
        .map(ToOwned::to_owned)
        .or_else(|| folder.as_deref().and_then(last))
        .or_else(|| repo.as_ref().and_then(|repo| last(&repo.key)))
        .unwrap_or_default();
    let name = valid_name(&name)?;
    let summary = valid_summary(summary)?;
    let now = now_ms();
    let mut tx = app.db.write().await?;
    let taken: Vec<String> = sqlx::query_scalar("SELECT slug FROM projects WHERE workspace_id = ?1")
        .bind(caller.workspace_id)
        .fetch_all(&mut *tx)
        .await?;
    let slug = free_slug(&name, "project", |slug| {
        RESERVED.contains(&slug) || taken.iter().any(|other| other == slug)
    });
    let id = sqlx::query(
        "INSERT INTO projects(workspace_id, slug, name, summary, repo_url, repo_key, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
    )
    .bind(caller.workspace_id)
    .bind(&slug)
    .bind(&name)
    .bind(summary)
    .bind(repo.as_ref().map_or("", |repo| repo.url.as_str()))
    .bind(repo.as_ref().map(|repo| repo.key.as_str()))
    .bind(now)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    if let Some(folder) = &folder {
        remember_folder(&mut tx, caller, id, folder).await?;
    }
    activity::note(&mut tx, caller, Some(id), Action::AddedProject, "", 1).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Projects, None);
    find(app, caller, &slug).await
}

pub async fn change(app: &App, caller: &Caller, slug: &str, change: &ProjectChange) -> Result<Project> {
    caller.must_write()?;
    let project = find(app, caller, slug).await?;
    let name = valid_name(&change.name)?;
    let summary = valid_summary(&change.summary)?;
    let repo = match change.repo_url.trim() {
        "" => None,
        text => Some(parse_repo(text).ok_or_else(|| {
            Error::bad_request("invalid_repo", "that is not the address of a repository")
        })?),
    };
    let mut tx = app.db.write().await?;
    sqlx::query(
        "UPDATE projects SET name = ?1, summary = ?2, repo_url = ?3, repo_key = ?4, updated_at = ?5
          WHERE id = ?6",
    )
    .bind(&name)
    .bind(summary)
    .bind(repo.as_ref().map_or("", |repo| repo.url.as_str()))
    .bind(repo.as_ref().map(|repo| repo.key.as_str()))
    .bind(now_ms())
    .bind(project.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Projects, Some(slug));
    find(app, caller, slug).await
}

/// Deletes a project with its map, Varchive and plans. Pieces in the Vardrobe stay.
pub async fn remove(app: &App, caller: &Caller, slug: &str) -> Result<()> {
    caller.must_own()?;
    let project = find(app, caller, slug).await?;
    let mut tx = app.db.write().await?;
    sqlx::query("DELETE FROM projects WHERE id = ?1").bind(project.id).execute(&mut *tx).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Projects, None);
    Ok(())
}

/// Where this person keeps the project, the latest first.
pub async fn folder_of(app: &App, caller: &Caller, project_id: i64) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT path FROM folders WHERE project_id = ?1 AND user_id = ?2 ORDER BY seen_at DESC LIMIT 1",
    )
    .bind(project_id)
    .bind(caller.user_id)
    .fetch_optional(&app.db.read)
    .await?)
}

async fn remember_folder(
    tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
    caller: &Caller,
    project_id: i64,
    folder: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO folders(project_id, user_id, path, seen_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(project_id, user_id, path) DO UPDATE SET seen_at = excluded.seen_at",
    )
    .bind(project_id)
    .bind(caller.user_id)
    .bind(folder)
    .bind(now_ms())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// First parts of addresses in the web app, which no project may take.
const RESERVED: &[&str] = &[
    "api",
    "assets",
    "connect",
    "healthz",
    "join",
    "login",
    "mcp",
    "new",
    "reports",
    "routines",
    "rules",
    "scan",
    "settings",
    "skills",
    "suggestions",
    "vardrobe",
];

fn valid_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(Error::bad_request("invalid_name", "a project needs a name of 1 to 80 characters"));
    }
    Ok(name.to_owned())
}

fn valid_summary(summary: &str) -> Result<&str> {
    let summary = summary.trim();
    if summary.chars().count() > 600 {
        return Err(Error::bad_request("invalid_summary", "keep the summary under 600 characters"));
    }
    Ok(summary)
}

/// A name as part of an address: `Trolley (new)` becomes `trolley-new`.
pub fn slug_of(name: &str) -> String {
    let mut slug = String::new();
    for letter in name.chars().flat_map(char::to_lowercase) {
        if letter.is_alphanumeric() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= 60 {
            break;
        }
    }
    slug.trim_end_matches('-').to_owned()
}

/// The first of `name`, `name-2`, `name-3` and so on that is not taken.
pub fn free_slug(name: &str, fallback: &str, taken: impl Fn(&str) -> bool) -> String {
    let slug = match slug_of(name) {
        slug if slug.is_empty() => fallback.to_owned(),
        slug => slug,
    };
    if !taken(&slug) {
        return slug;
    }
    (2..).map(|number| format!("{slug}-{number}")).find(|slug| !taken(slug)).unwrap_or(slug)
}

#[derive(Debug, PartialEq)]
struct Repo {
    /// Host and path in lower case, which is the same however it was cloned.
    key: String,
    url: String,
}

/// Understands what `git remote get-url` prints. An account or password in it
/// is dropped here, before anything is stored.
fn parse_repo(text: &str) -> Option<Repo> {
    let text = text.trim();
    let (authority, path) = match text.split_once("://") {
        Some(("http" | "https" | "ssh" | "git" | "git+ssh", rest)) => rest.split_once('/')?,
        Some(_) => return None,
        None => match text.split_once(':') {
            Some((authority, path)) if !authority.contains('/') => (authority, path),
            _ => text.split_once('/')?,
        },
    };
    let host = authority.rsplit('@').next()?.split(':').next()?.to_lowercase();
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let plain = |letter: char| letter.is_alphanumeric() || "._~-/".contains(letter);
    if !host.contains('.') || path.is_empty() || !host.chars().all(plain) || !path.chars().all(plain) {
        return None;
    }
    Some(Repo { key: format!("{host}/{}", path.to_lowercase()), url: format!("https://{host}/{path}") })
}

/// An absolute path with forward slashes and no slash at the end.
fn tidy_folder(folder: &str) -> Option<String> {
    let folder = folder.trim().replace('\\', "/");
    let folder = folder.trim_end_matches('/');
    let absolute = folder.starts_with('/') || folder.get(1..3) == Some(":/");
    (absolute && folder.len() <= 1000 && !folder.chars().any(char::is_control))
        .then(|| folder.to_owned())
}

fn is_inside(folder: &str, parent: &str) -> bool {
    folder.strip_prefix(parent).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_the_same_however_it_was_cloned() {
        for text in [
            "git@github.com:Budsft/avarx.git",
            "https://github.com/Budsft/avarx",
            "https://github.com/Budsft/avarx.git/",
            "ssh://git@github.com:22/Budsft/avarx.git",
            "https://vera:ghp_secret@github.com/Budsft/avarx.git",
            "github.com/Budsft/avarx",
        ] {
            let repo = parse_repo(text).unwrap();
            assert_eq!(repo.key, "github.com/budsft/avarx", "{text}");
            assert_eq!(repo.url, "https://github.com/Budsft/avarx", "{text}");
        }
        for text in ["", "/home/vera/avarx", "file:///srv/avarx.git", "C:\\code\\avarx", "not a repo"] {
            assert_eq!(parse_repo(text), None, "{text}");
        }
    }

    #[test]
    fn folders_are_compared_as_paths() {
        assert_eq!(tidy_folder("/home/vera/code/").as_deref(), Some("/home/vera/code"));
        assert_eq!(tidy_folder("C:\\code\\avarx").as_deref(), Some("C:/code/avarx"));
        assert_eq!(tidy_folder("code/avarx"), None);
        assert!(is_inside("/code/harbour/web", "/code/harbour"));
        assert!(is_inside("/code/harbour", "/code/harbour"));
        assert!(!is_inside("/code/harbour2", "/code/harbour"));
    }

    #[test]
    fn slugs_are_short_readable_and_free() {
        assert_eq!(slug_of("Trolley (new)"), "trolley-new");
        assert_eq!(slug_of("  Größe & Co. "), "größe-co");
        assert_eq!(free_slug("Map", "x", |slug| slug == "map"), "map-2");
        assert_eq!(free_slug("!!", "project", |_| false), "project");
    }
}

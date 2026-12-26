//! The Vardrobe: parts of interfaces, taken out of projects to be used again.
//! Every piece has a number for good, a kind, tags, code that runs on its own,
//! and the original code it was taken from.

mod preview;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

pub use preview::{POLICY as PREVIEW_POLICY, doubts, preview};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    projects::Project,
    state::App,
    words::words,
};

const MAX_CODE: usize = 400_000;
const MAX_FILES: usize = 20;
const MAX_TAGS: usize = 12;
/// A screenshot of a part takes 5 to 50 KB. All of them stay in the database
/// and in every backup, and an AI writes each one out as text.
const MAX_PICTURE: usize = 100 * 1024;

words! {
    /// The sections of the Vardrobe, in the order people see them.
    PieceKind {
        Button = "button",
        Input = "input",
        Dialog = "dialog",
        Menu = "menu",
        Navigation = "navigation",
        Card = "card",
        List = "list",
        Media = "media",
        Feedback = "feedback",
        Loading = "loading",
        Chart = "chart",
        Text = "text",
        Layout = "layout",
        Effect = "effect",
        Other = "other",
    }

    /// What a piece is shown on.
    Stage { Light = "light", Dark = "dark" }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct PieceCard {
    pub number: i64,
    pub name: String,
    pub kind: PieceKind,
    pub summary: String,
    pub tags: Vec<String>,
    pub stage: Stage,
    /// Whether it can be shown alive. Otherwise it has a picture, or nothing.
    pub runs: bool,
    pub has_picture: bool,
    /// Slug and name of the project it is from. The slug is gone with the project.
    pub project: (Option<String>, String),
    pub source_path: String,
    /// In how many projects it is used.
    pub uses: i64,
    pub updated_at: i64,
    pub who: Option<String>,
    pub via: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    #[serde(flatten)]
    pub card: PieceCard,
    pub how_to: String,
    pub html: String,
    pub css: String,
    pub js: String,
    pub source_commit: String,
    pub files: Vec<PieceFile>,
    /// Slug and name of the projects that took it.
    pub used_in: Vec<(String, String)>,
    pub created_at: i64,
}

/// A file as it was in the project.
#[derive(Debug, Clone, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct PieceFile {
    pub path: String,
    pub content: String,
}

/// What an AI sends. What it leaves out of a piece that exists stays.
#[derive(Debug, Default)]
pub struct Cut {
    pub name: Option<String>,
    pub kind: Option<PieceKind>,
    pub tags: Option<Vec<String>>,
    pub summary: Option<String>,
    pub how_to: Option<String>,
    pub html: Option<String>,
    pub css: Option<String>,
    pub js: Option<String>,
    pub stage: Option<Stage>,
    pub picture: Option<Vec<u8>>,
    pub source_path: Option<String>,
    pub files: Option<Vec<PieceFile>>,
}

/// What a person can correct in the browser.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PieceText {
    pub name: String,
    pub kind: PieceKind,
    pub tags: Vec<String>,
    pub summary: String,
    pub how_to: String,
    pub stage: Stage,
}

#[derive(FromRow)]
struct Row {
    id: i64,
    number: i64,
    name: String,
    kind: PieceKind,
    summary: String,
    tags: Option<String>,
    stage: Stage,
    runs: bool,
    has_picture: bool,
    slug: Option<String>,
    project_name: String,
    source_path: String,
    uses: i64,
    updated_at: i64,
    who: Option<String>,
    via: String,
}

impl From<Row> for PieceCard {
    fn from(row: Row) -> Self {
        Self {
            number: row.number,
            name: row.name,
            kind: row.kind,
            summary: row.summary,
            tags: row
                .tags
                .map(|tags| tags.split(',').map(ToOwned::to_owned).collect())
                .unwrap_or_default(),
            stage: row.stage,
            runs: row.runs,
            has_picture: row.has_picture,
            project: (row.slug, row.project_name),
            source_path: row.source_path,
            uses: row.uses,
            updated_at: row.updated_at,
            who: row.who,
            via: row.via,
        }
    }
}

/// All pieces, or the one with this number.
async fn rows(app: &App, caller: &Caller, number: Option<i64>) -> Result<Vec<Row>> {
    Ok(sqlx::query_as(
        "SELECT c.id, c.number, c.name, c.kind, c.summary, c.stage, c.html <> '' AS runs,
                (SELECT GROUP_CONCAT(tag) FROM (SELECT tag FROM piece_tags WHERE piece_id = c.id ORDER BY tag))
                    AS tags,
                c.picture IS NOT NULL AS has_picture, p.slug, COALESCE(p.name, c.project_name) AS project_name,
                c.source_path, (SELECT COUNT(*) FROM piece_uses WHERE piece_id = c.id) AS uses,
                c.updated_at, u.username AS who, c.updated_via AS via
           FROM pieces c LEFT JOIN projects p ON p.id = c.project_id LEFT JOIN users u ON u.id = c.updated_by
          WHERE c.workspace_id = ?1 AND (?2 IS NULL OR c.number = ?2) ORDER BY c.number DESC",
    )
    .bind(caller.workspace_id)
    .bind(number)
    .fetch_all(&app.db.read)
    .await?)
}

/// The newest first.
pub async fn list(app: &App, caller: &Caller) -> Result<Vec<PieceCard>> {
    Ok(rows(app, caller, None).await?.into_iter().map(PieceCard::from).collect())
}

fn unknown(number: i64) -> Error {
    Error::not_found("unknown_piece", format!("there is no piece No. {number}"))
}

pub async fn read(app: &App, caller: &Caller, number: i64) -> Result<Piece> {
    let row = rows(app, caller, Some(number)).await?.pop().ok_or_else(|| unknown(number))?;
    let id = row.id;
    let (how_to, html, css, js, source_commit, created_at): (
        String,
        String,
        String,
        String,
        String,
        i64,
    ) = sqlx::query_as(
        "SELECT how_to, html, css, js, source_commit, created_at FROM pieces WHERE id = ?1",
    )
    .bind(id)
    .fetch_one(&app.db.read)
    .await?;
    let files =
        sqlx::query_as("SELECT path, content FROM piece_files WHERE piece_id = ?1 ORDER BY position")
            .bind(id)
            .fetch_all(&app.db.read)
            .await?;
    let used_in = sqlx::query_as(
        "SELECT p.slug, p.name FROM piece_uses u JOIN projects p ON p.id = u.project_id
          WHERE u.piece_id = ?1 ORDER BY u.at",
    )
    .bind(id)
    .fetch_all(&app.db.read)
    .await?;
    Ok(Piece { card: row.into(), how_to, html, css, js, source_commit, files, used_in, created_at })
}

/// The picture and its type.
pub async fn picture(app: &App, caller: &Caller, number: i64) -> Result<(Vec<u8>, String)> {
    sqlx::query_as(
        "SELECT picture, picture_type FROM pieces
          WHERE workspace_id = ?1 AND number = ?2 AND picture IS NOT NULL",
    )
    .bind(caller.workspace_id)
    .bind(number)
    .fetch_optional(&app.db.read)
    .await?
    .ok_or_else(|| unknown(number))
}

/// Hangs a new piece into the Vardrobe, or replaces parts of an old one.
/// Gives its number.
pub async fn save(
    app: &App,
    caller: &Caller,
    project: &Project,
    number: Option<i64>,
    cut: &Cut,
) -> Result<i64> {
    caller.must_write()?;
    let invalid = |message: String| Error::bad_request("invalid_piece", message);
    let name = cut.name.as_deref().map(checked_name).transpose()?;
    let picture_type = cut.picture.as_deref().map(picture_type).transpose()?;
    let code = [&cut.html, &cut.css, &cut.js, &cut.summary, &cut.how_to];
    let files = cut.files.as_deref().unwrap_or_default();
    let letters: usize = code.iter().map(|part| part.as_ref().map_or(0, String::len)).sum::<usize>()
        + files.iter().map(|file| file.path.len() + file.content.len()).sum::<usize>();
    if letters > MAX_CODE || files.len() > MAX_FILES {
        return Err(invalid(format!(
            "a piece has room for {MAX_CODE} characters and {MAX_FILES} files; take only what it needs"
        )));
    }

    let mut tx = app.db.write().await?;
    let now = now_ms();
    let (id, number) = match number {
        Some(number) => {
            let id: Option<i64> =
                sqlx::query_scalar("SELECT id FROM pieces WHERE workspace_id = ?1 AND number = ?2")
                    .bind(caller.workspace_id)
                    .bind(number)
                    .fetch_optional(&mut *tx)
                    .await?;
            (id.ok_or_else(|| unknown(number))?, number)
        }
        None => {
            let name = name.ok_or_else(|| invalid("a new piece needs a `name`".into()))?;
            let kind = cut.kind.ok_or_else(|| invalid("a new piece needs a `kind`".into()))?;
            let has_html = cut.html.as_deref().is_some_and(|html| !html.trim().is_empty());
            if !has_html && cut.picture.is_none() {
                return Err(invalid("a piece needs `html` to show, or a `picture`".into()));
            }
            let twin: Option<i64> = sqlx::query_scalar(
                "SELECT number FROM pieces WHERE workspace_id = ?1 AND project_id = ?2
                    AND name = ?3 COLLATE NOCASE",
            )
            .bind(caller.workspace_id)
            .bind(project.id)
            .bind(name)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(twin) = twin {
                return Err(Error::conflict(
                    "piece_exists",
                    format!(
                        "No. {twin} from this project is called {name:?} already; pass `number: {twin}` to \
                         replace it, or choose another name"
                    ),
                ));
            }
            let number: i64 = sqlx::query_scalar(
                "UPDATE workspaces SET pieces = pieces + 1 WHERE id = ?1 RETURNING pieces",
            )
            .bind(caller.workspace_id)
            .fetch_one(&mut *tx)
            .await?;
            let id = sqlx::query(
                "INSERT INTO pieces(workspace_id, number, project_id, project_name, name, kind,
                                    source_commit, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            )
            .bind(caller.workspace_id)
            .bind(number)
            .bind(project.id)
            .bind(&project.name)
            .bind(name)
            .bind(kind)
            .bind(&project.commit_id)
            .bind(now)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
            (id, number)
        }
    };
    sqlx::query(
        "UPDATE pieces SET name = COALESCE(?1, name), kind = COALESCE(?2, kind),
                summary = COALESCE(?3, summary), how_to = COALESCE(?4, how_to), html = COALESCE(?5, html),
                css = COALESCE(?6, css), js = COALESCE(?7, js), stage = COALESCE(?8, stage),
                picture = COALESCE(?9, picture), picture_type = COALESCE(?10, picture_type),
                source_path = COALESCE(?11, source_path), updated_at = ?12, updated_by = ?13,
                updated_via = ?14 WHERE id = ?15",
    )
    .bind(name)
    .bind(cut.kind)
    .bind(cut.summary.as_deref().map(str::trim))
    .bind(cut.how_to.as_deref().map(str::trim))
    .bind(cut.html.as_deref().map(str::trim))
    .bind(cut.css.as_deref().map(str::trim))
    .bind(cut.js.as_deref().map(str::trim))
    .bind(cut.stage)
    .bind(cut.picture.as_deref())
    .bind(picture_type)
    .bind(cut.source_path.as_deref().map(str::trim))
    .bind(now)
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if let Some(tags) = &cut.tags {
        store_tags(&mut tx, id, tags).await?;
    }
    if let Some(files) = &cut.files {
        sqlx::query("DELETE FROM piece_files WHERE piece_id = ?1").bind(id).execute(&mut *tx).await?;
        for (position, file) in files.iter().enumerate() {
            sqlx::query(
                "INSERT OR REPLACE INTO piece_files(piece_id, position, path, content) VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(id)
            .bind(i64::try_from(position).unwrap_or(i64::MAX))
            .bind(file.path.trim())
            .bind(&file.content)
            .execute(&mut *tx)
            .await?;
        }
    }
    let name: String =
        sqlx::query_scalar("SELECT name FROM pieces WHERE id = ?1").bind(id).fetch_one(&mut *tx).await?;
    activity::note(&mut tx, caller, Some(project.id), Action::Collected, &name, 1).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Vardrobe, None);
    Ok(number)
}

/// Corrects what is said about a piece.
pub async fn change(app: &App, caller: &Caller, number: i64, text: &PieceText) -> Result<()> {
    caller.must_write()?;
    let name = checked_name(&text.name)?;
    let mut tx = app.db.write().await?;
    let id: Option<i64> = sqlx::query_scalar(
        "UPDATE pieces SET name = ?1, kind = ?2, summary = ?3, how_to = ?4, stage = ?5, updated_at = ?6
          WHERE workspace_id = ?7 AND number = ?8 RETURNING id",
    )
    .bind(name)
    .bind(text.kind)
    .bind(text.summary.trim())
    .bind(text.how_to.trim())
    .bind(text.stage)
    .bind(now_ms())
    .bind(caller.workspace_id)
    .bind(number)
    .fetch_optional(&mut *tx)
    .await?;
    store_tags(&mut tx, id.ok_or_else(|| unknown(number))?, &text.tags).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Vardrobe, None);
    Ok(())
}

/// Throws a piece away, which only people do. Its number stays empty.
pub async fn remove(app: &App, caller: &Caller, number: i64) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let gone = sqlx::query("DELETE FROM pieces WHERE workspace_id = ?1 AND number = ?2")
        .bind(caller.workspace_id)
        .bind(number)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(unknown(number));
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Vardrobe, None);
    Ok(())
}

/// Remembers that a project uses a piece now.
pub async fn take(app: &App, caller: &Caller, number: i64, into: &Project) -> Result<()> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let (id, name): (i64, String) =
        sqlx::query_as("SELECT id, name FROM pieces WHERE workspace_id = ?1 AND number = ?2")
            .bind(caller.workspace_id)
            .bind(number)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| unknown(number))?;
    let new = sqlx::query(
        "INSERT INTO piece_uses(piece_id, project_id, at, via) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(into.id)
    .bind(now_ms())
    .bind(caller.via())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if new > 0 {
        activity::note(&mut tx, caller, Some(into.id), Action::TookPiece, &name, 1).await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Vardrobe, None);
    Ok(())
}

fn checked_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(Error::bad_request("invalid_name", "a piece needs a name of 1 to 60 characters"));
    }
    Ok(name)
}

/// Tags are written the same way every time, or nobody would find anything.
fn tidy_tags(tags: &[String]) -> BTreeSet<String> {
    let tidy = |tag: &String| {
        let words = tag.to_lowercase();
        let words =
            words.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join("-").chars().take(30).collect::<String>()
    };
    tags.iter().map(tidy).filter(|tag| !tag.is_empty()).take(MAX_TAGS).collect()
}

async fn store_tags(tx: &mut Transaction<'static, Sqlite>, id: i64, tags: &[String]) -> Result<()> {
    sqlx::query("DELETE FROM piece_tags WHERE piece_id = ?1").bind(id).execute(&mut **tx).await?;
    for tag in tidy_tags(tags) {
        sqlx::query("INSERT INTO piece_tags(piece_id, tag) VALUES (?1, ?2)")
            .bind(id)
            .bind(tag)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// The type by what the file begins with. Only the two formats that keep a
/// picture small. Pieces from before may still have another one.
fn picture_type(bytes: &[u8]) -> Result<&'static str> {
    let kind = match bytes {
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f' | b's', ..] => "image/avif",
        [0xff, 0x0a, ..] | [0, 0, 0, 0x0c, b'J', b'X', b'L', b' ', 0x0d, 0x0a, 0x87, 0x0a, ..] => {
            "image/jxl"
        }
        _ => {
            return Err(Error::bad_request(
                "invalid_picture",
                "send the picture as AVIF or JPEG XL in Base64; `avifenc -q 60 shot.png shot.avif` makes one \
                 from a PNG",
            ));
        }
    };
    if bytes.len() > MAX_PICTURE {
        return Err(Error::bad_request(
            "picture_too_large",
            format!(
                "the picture has {} KB, and there is room for {}; cut it down to the part, make it smaller, \
                 or lower its quality",
                bytes.len().div_ceil(1024),
                MAX_PICTURE / 1024
            ),
        ));
    }
    Ok(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_written_the_same_way_every_time() {
        let tags = ["Dark Mode", "dark-mode", " Hover! ", "", "größe"].map(ToOwned::to_owned);
        let tidy: Vec<_> = tidy_tags(&tags).into_iter().collect();
        assert_eq!(tidy, ["dark-mode", "größe", "hover"]);
    }

    #[test]
    fn a_picture_is_what_it_begins_with() {
        assert_eq!(picture_type(b"\0\0\0\x20ftypavif\0\0\0\0").unwrap(), "image/avif");
        assert_eq!(picture_type(b"\xff\x0a\xfa\x2c").unwrap(), "image/jxl");
        assert_eq!(picture_type(b"\0\0\0\x0cJXL \r\n\x87\n\0\0").unwrap(), "image/jxl");
        for other in [&b"\x89PNG\r\n"[..], b"\xff\xd8\xff\xe0", b"<svg onload=alert(1)>", b""] {
            assert!(picture_type(other).is_err(), "{other:?}");
        }
        let mut large = b"\xff\x0a".to_vec();
        large.resize(MAX_PICTURE, 0);
        assert!(picture_type(&large).is_ok());
        large.push(0);
        assert!(picture_type(&large).is_err());
    }
}

//! Private pages of a project: how it works, how to run it, and why it is the
//! way it is. They are for people and AIs, and stay out of the repository.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    projects::{Project, free_slug, slug_of},
    state::App,
    text::must_be_seen,
};

const MAX_LETTERS: usize = 200_000;
/// Older versions than these are of no use to anybody.
const MAX_VERSIONS: i64 = 50;

/// What a text refers to, as far as it exists.
#[derive(Debug, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Mentions {
    /// What is written between `[[` and `]]`, with the address of that page.
    pub pages: Vec<(String, String)>,
    /// Keys on the map that are written after an `@`.
    pub places: Vec<String>,
}

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct PageCard {
    pub slug: String,
    pub title: String,
    pub sensitive: bool,
    pub updated_at: i64,
    pub who: Option<String>,
    pub via: String,
    #[sqlx(skip)]
    pub mentions: Mentions,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Varchive {
    pub pages: Vec<PageCard>,
    /// How many sensitive pages the caller may not see.
    pub hidden: usize,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct VarchivePage {
    #[serde(flatten)]
    pub card: PageCard,
    pub body: String,
}

#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct PageVersion {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub at: i64,
    pub who: Option<String>,
    pub via: String,
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageText {
    pub title: String,
    pub body: String,
    pub sensitive: bool,
    /// `updatedAt` of the page that was changed, or nothing for a new one.
    #[serde(default)]
    pub updated_at: Option<i64>,
}

/// All pages the caller may see.
pub async fn list(app: &App, caller: &Caller, project: &Project) -> Result<Varchive> {
    let mut pages: Vec<PageCard> = sqlx::query_as(
        "SELECT p.slug, p.title, p.sensitive, p.updated_at, u.username AS who, p.updated_via AS via
           FROM pages p LEFT JOIN users u ON u.id = p.updated_by
          WHERE p.project_id = ?1 ORDER BY p.title COLLATE NOCASE",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    let all = pages.len();
    pages.retain(|page| !page.sensitive || caller.sees_sensitive());
    let hidden = all - pages.len();
    let bodies: HashMap<String, String> =
        sqlx::query_as("SELECT slug, body FROM pages WHERE project_id = ?1")
            .bind(project.id)
            .fetch_all(&app.db.read)
            .await?
            .into_iter()
            .collect();
    let known: Vec<(String, String)> =
        pages.iter().map(|page| (page.slug.clone(), page.title.clone())).collect();
    let texts: Vec<&str> =
        pages.iter().map(|page| bodies.get(&page.slug).map_or("", String::as_str)).collect();
    let mentions = mentions_among(app, project, &known, &texts).await?;
    for (page, mentions) in pages.iter_mut().zip(mentions) {
        page.mentions = mentions;
    }
    Ok(Varchive { pages, hidden })
}

/// What a text of this project refers to.
pub async fn mentions(app: &App, caller: &Caller, project: &Project, text: &str) -> Result<Mentions> {
    Ok(mentions_in(app, caller, project, &[text]).await?.remove(0))
}

/// The same for several texts at once.
pub async fn mentions_in(
    app: &App,
    caller: &Caller,
    project: &Project,
    texts: &[&str],
) -> Result<Vec<Mentions>> {
    let pages: Vec<(String, String)> =
        sqlx::query_as("SELECT slug, title FROM pages WHERE project_id = ?1 AND (sensitive = 0 OR ?2)")
            .bind(project.id)
            .bind(caller.sees_sensitive())
            .fetch_all(&app.db.read)
            .await?;
    mentions_among(app, project, &pages, texts).await
}

async fn mentions_among(
    app: &App,
    project: &Project,
    pages: &[(String, String)],
    texts: &[&str],
) -> Result<Vec<Mentions>> {
    let split: Vec<(String, Vec<&str>)> = texts.iter().map(|text| prose_and_code(text)).collect();
    let mut wanted: HashSet<&str> =
        split.iter().flat_map(|(prose, _)| places_in(prose)).flatten().collect();
    wanted.extend(split.iter().flat_map(|(_, code)| code));
    let known: HashSet<String> = sqlx::query_scalar(
        "SELECT key FROM nodes WHERE project_id = ?1 AND key IN (SELECT value FROM json_each(?2))",
    )
    .bind(project.id)
    .bind(serde_json::to_string(&wanted)?)
    .fetch_all(&app.db.read)
    .await?
    .into_iter()
    .collect();
    let find = |name: &str| {
        let (lower, slug) = (name.to_lowercase(), slug_of(name));
        let by_title = pages.iter().find(|(_, title)| title.to_lowercase() == lower);
        // A page keeps its address when it is renamed, so old links still work.
        by_title.or_else(|| pages.iter().find(|(known, _)| *known == slug)).map(|(slug, _)| slug)
    };
    Ok(split
        .iter()
        .map(|(prose, code)| {
            let mut mentions = Mentions::default();
            for name in pages_in(prose) {
                if let Some(slug) = find(name)
                    && !mentions.pages.iter().any(|(other, _)| other == name)
                {
                    mentions.pages.push((name.to_owned(), slug.clone()));
                }
            }
            // People write `@src/db.rs`, and AIs like to put a path in backticks.
            for spellings in places_in(prose).chain(code.iter().map(|path| vec![*path])) {
                if let Some(key) = spellings.into_iter().find(|key| known.contains(*key))
                    && !mentions.places.iter().any(|other| other == key)
                {
                    mentions.places.push(key.to_owned());
                }
            }
            mentions
        })
        .collect())
}

/// What is between backticks, and all the rest. Blocks of code are neither.
fn prose_and_code(text: &str) -> (String, Vec<&str>) {
    let mut prose = String::with_capacity(text.len());
    let mut code = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced {
            prose.extend(line.split('`').step_by(2));
            prose.push('\n');
            code.extend(line.split('`').skip(1).step_by(2));
        }
    }
    (prose, code)
}

fn pages_in(prose: &str) -> impl Iterator<Item = &str> {
    prose.split("[[").skip(1).filter_map(|rest| {
        let (name, _) = rest.split_once("]]")?;
        let name = name.trim();
        (!name.is_empty() && !name.contains('\n')).then_some(name)
    })
}

/// What is written after each `@`, and the same without the punctuation that
/// may follow it in a sentence.
fn places_in(prose: &str) -> impl Iterator<Item = Vec<&str>> {
    prose.match_indices('@').filter_map(|(at, _)| {
        let before = prose[..at].chars().next_back();
        if before.is_some_and(|letter| letter.is_alphanumeric()) {
            return None;
        }
        let rest = &prose[at + 1..];
        let ends = |letter: char| letter.is_whitespace() || "\"',;<>|".contains(letter);
        let mut name = &rest[..rest.find(ends).unwrap_or(rest.len())];
        let mut spellings = vec![name];
        while let Some(shorter) = name.strip_suffix(['.', ':', ')', ']', '*', '_', '!', '?']) {
            name = shorter;
            spellings.push(name);
        }
        Some(spellings)
    })
}

/// The page by its address or its title.
async fn find(app: &App, caller: &Caller, project: &Project, name: &str) -> Result<i64> {
    let page: Option<(i64, bool)> = sqlx::query_as(
        "SELECT id, sensitive FROM pages WHERE project_id = ?1 AND (slug = ?2 OR title = ?2 COLLATE NOCASE)
          ORDER BY slug = ?2 DESC LIMIT 1",
    )
    .bind(project.id)
    .bind(name.trim())
    .fetch_optional(&app.db.read)
    .await?;
    match page {
        Some((_, true)) if !caller.sees_sensitive() => {
            Err(Error::Forbidden("that page is sensitive, and you are not allowed to read those"))
        }
        Some((id, _)) => Ok(id),
        None => Err(Error::not_found("unknown_page", format!("there is no page {name:?}"))),
    }
}

pub async fn read(app: &App, caller: &Caller, project: &Project, name: &str) -> Result<VarchivePage> {
    let id = find(app, caller, project, name).await?;
    let mut card: PageCard = sqlx::query_as(
        "SELECT p.slug, p.title, p.sensitive, p.updated_at, u.username AS who, p.updated_via AS via
           FROM pages p LEFT JOIN users u ON u.id = p.updated_by WHERE p.id = ?1",
    )
    .bind(id)
    .fetch_one(&app.db.read)
    .await?;
    let body: String = sqlx::query_scalar("SELECT body FROM pages WHERE id = ?1")
        .bind(id)
        .fetch_one(&app.db.read)
        .await?;
    card.mentions = mentions(app, caller, project, &body).await?;
    Ok(VarchivePage { card, body })
}

fn check(text: &PageText) -> Result<(&str, String)> {
    let title = text.title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        return Err(Error::bad_request("invalid_title", "a page needs a title of 1 to 120 characters"));
    }
    if text.body.chars().count() > MAX_LETTERS {
        return Err(Error::bad_request(
            "too_long",
            format!("a page has room for {MAX_LETTERS} characters"),
        ));
    }
    Ok((title, text.body.replace("\r\n", "\n").trim_end().to_owned()))
}

/// The front page shows what was written. The title of a sensitive page may
/// already say too much there.
const SENSITIVE_PAGE: &str = "a sensitive page";

fn shown(title: &str, sensitive: bool) -> &str {
    if sensitive { SENSITIVE_PAGE } else { title }
}

/// Adds a page and gives its address.
pub async fn add(app: &App, caller: &Caller, project: &Project, text: &PageText) -> Result<String> {
    caller.must_write()?;
    let (title, body) = check(text)?;
    let mut tx = app.db.write().await?;
    let taken: Vec<(String, String)> =
        sqlx::query_as("SELECT slug, title FROM pages WHERE project_id = ?1")
            .bind(project.id)
            .fetch_all(&mut *tx)
            .await?;
    if taken.iter().any(|(_, other)| other.to_lowercase() == title.to_lowercase()) {
        return Err(Error::conflict("page_exists", format!("there is a page {title:?} already")));
    }
    let slug =
        free_slug(title, "page", |slug| slug == "new" || taken.iter().any(|(other, _)| other == slug));
    sqlx::query(
        "INSERT INTO pages(project_id, slug, title, body, sensitive, created_at, updated_at, updated_by,
                           updated_via) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8)",
    )
    .bind(project.id)
    .bind(&slug)
    .bind(title)
    .bind(body)
    .bind(text.sensitive)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(caller.via())
    .execute(&mut *tx)
    .await?;
    let subject = shown(title, text.sensitive);
    activity::note(&mut tx, caller, Some(project.id), Action::Wrote, subject, 1).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Varchive, Some(&project.slug));
    Ok(slug)
}

/// Changes a page and keeps what it said before. Its address stays.
pub async fn change(
    app: &App,
    caller: &Caller,
    project: &Project,
    name: &str,
    text: &PageText,
) -> Result<()> {
    caller.must_write()?;
    let (title, body) = check(text)?;
    let id = find(app, caller, project, name).await?;
    let mut tx = app.db.write().await?;
    let (updated_at, was_sensitive, old_title, old_body): (i64, bool, String, String) =
        sqlx::query_as("SELECT updated_at, sensitive, title, body FROM pages WHERE id = ?1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    must_be_seen(Some(updated_at), text.updated_at)?;
    // An AI may close a page, but only a person opens it again.
    let sensitive = text.sensitive || (was_sensitive && caller.token.is_some());
    if (title, &body, sensitive) == (old_title.as_str(), &old_body, was_sensitive) {
        return Ok(());
    }
    keep_version(&mut tx, id).await?;
    sqlx::query(
        "UPDATE pages SET title = ?1, body = ?2, sensitive = ?3, updated_at = ?4, updated_by = ?5,
                updated_via = ?6 WHERE id = ?7",
    )
    .bind(title)
    .bind(body)
    .bind(sensitive)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if sensitive && !was_sensitive {
        hide_titles(&mut tx, project.id, id).await?;
    }
    let subject = shown(title, sensitive);
    activity::note(&mut tx, caller, Some(project.id), Action::Wrote, subject, 1).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Varchive, Some(&project.slug));
    Ok(())
}

/// Takes the titles that a page had while it was open off the front page.
async fn hide_titles(
    tx: &mut Transaction<'static, Sqlite>,
    project_id: i64,
    page_id: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE activity SET subject = ?1 WHERE project_id = ?2 AND action = ?3
            AND subject IN (SELECT title FROM page_versions WHERE page_id = ?4)",
    )
    .bind(SENSITIVE_PAGE)
    .bind(project_id)
    .bind(Action::Wrote)
    .bind(page_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Remembers what a page says before it is changed.
async fn keep_version(tx: &mut Transaction<'static, Sqlite>, page_id: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO page_versions(page_id, title, body, at, user_id, via)
         SELECT id, title, body, updated_at, updated_by, updated_via FROM pages WHERE id = ?1",
    )
    .bind(page_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM page_versions WHERE page_id = ?1 AND id NOT IN
            (SELECT id FROM page_versions WHERE page_id = ?1 ORDER BY id DESC LIMIT ?2)",
    )
    .bind(page_id)
    .bind(MAX_VERSIONS)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn versions(
    app: &App,
    caller: &Caller,
    project: &Project,
    name: &str,
) -> Result<Vec<PageVersion>> {
    let id = find(app, caller, project, name).await?;
    Ok(sqlx::query_as(
        "SELECT v.id, v.title, v.body, v.at, u.username AS who, v.via FROM page_versions v
           LEFT JOIN users u ON u.id = v.user_id WHERE v.page_id = ?1 ORDER BY v.id DESC",
    )
    .bind(id)
    .fetch_all(&app.db.read)
    .await?)
}

/// Deletes a page with all its versions, which only people do.
pub async fn remove(app: &App, caller: &Caller, project: &Project, name: &str) -> Result<()> {
    caller.must_steer()?;
    let id = find(app, caller, project, name).await?;
    let mut tx = app.db.write().await?;
    sqlx::query("DELETE FROM pages WHERE id = ?1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Varchive, Some(&project.slug));
    Ok(())
}

/// Address, title and the fitting line of each page that contains a text.
pub async fn search(
    app: &App,
    caller: &Caller,
    project: &Project,
    text: &str,
) -> Result<Vec<(String, String, String)>> {
    let wanted = text.trim().to_lowercase();
    let pages: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT slug, title, body FROM pages WHERE project_id = ?1 AND (sensitive = 0 OR ?2)
          ORDER BY updated_at DESC",
    )
    .bind(project.id)
    .bind(caller.sees_sensitive())
    .fetch_all(&app.db.read)
    .await?;
    let line = |body: &str| {
        let line = body.lines().find(|line| line.to_lowercase().contains(&wanted))?;
        Some(line.trim().chars().take(200).collect::<String>())
    };
    Ok(pages
        .into_iter()
        .filter_map(|(slug, title, body)| match line(&body) {
            Some(line) => Some((slug, title, line)),
            None => title.to_lowercase().contains(&wanted).then(|| (slug, title, String::new())),
        })
        .take(20)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_in_sentences_but_not_in_code() {
        let text = "See [[Deployment]] and (@src/db.rs), or @src/db.rs#Db::open.\n`[[no]] @no` mail@example.org\n\
                    ```\n@src/no.rs\n```\n@app/(shop)/page.tsx and `src/api.rs`";
        let (prose, code) = prose_and_code(text);
        assert_eq!(code, ["[[no]] @no", "src/api.rs"]);
        assert_eq!(pages_in(&prose).collect::<Vec<_>>(), ["Deployment"]);
        let places: Vec<_> = places_in(&prose).collect();
        assert_eq!(places.len(), 3, "{places:?}");
        assert_eq!(places[0], ["src/db.rs)", "src/db.rs"]);
        assert_eq!(places[1], ["src/db.rs#Db::open.", "src/db.rs#Db::open"]);
        assert_eq!(places[2], ["app/(shop)/page.tsx"]);
    }
}

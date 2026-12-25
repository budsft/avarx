//! A map as text, for an AI. Short on purpose: it reads this instead of the
//! code.

use std::{collections::BTreeMap, fmt::Write};

use sqlx::FromRow;

use super::{State, stand_out::stands_out};
use crate::{clock::written, error::Result, projects::Project, state::App};

/// One part of the work, about 6,000 tokens. Programs cut off much longer
/// answers, and an AI writes better about fifty files than about five hundred.
const PART: usize = 22_000;
const MAX_NAMES: usize = 24;
const MAX_NEIGHBOURS: usize = 9;

#[derive(Debug, FromRow)]
struct FileRow {
    id: i64,
    key: String,
    lines: i64,
    state: State,
    title: String,
    summary: String,
    region: Option<String>,
}

/// How many files there are, how many are described, and how many of those have
/// changed since.
pub async fn progress(app: &App, project_id: i64) -> Result<(i64, i64, i64)> {
    Ok(sqlx::query_as(
        "SELECT COUNT(*), COUNT(described_at),
                COALESCE(SUM(described_at IS NOT NULL AND described_hash <> hash), 0)
           FROM nodes WHERE project_id = ?1 AND kind = 'file'",
    )
    .bind(project_id)
    .fetch_one(&app.db.read)
    .await?)
}

/// The next files to describe, or nothing when all are.
pub async fn work(app: &App, project: &Project) -> Result<Option<String>> {
    let mut files: Vec<FileRow> = sqlx::query_as(
        "SELECT n.id, n.key, n.lines,
                CASE WHEN n.described_at IS NULL THEN 'unknown' ELSE 'changed' END AS state,
                n.title, n.summary, CASE WHEN r.origin <> 'folder' THEN r.key END AS region
           FROM nodes n LEFT JOIN regions r ON r.id = n.region_id
          WHERE n.project_id = ?1 AND n.kind = 'file'
            AND (n.described_at IS NULL OR n.described_hash <> n.hash)",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    if files.is_empty() {
        return Ok(None);
    }
    // Folder by folder, and what lies in a folder before the folders in it.
    files.sort_by(|a, b| a.key.rsplit_once('/').cmp(&b.key.rsplit_once('/')));
    let total = files.len();
    let mut text = String::new();
    let mut folder = None;
    let mut told = 0;
    for file in &files {
        let mut entry = String::new();
        let (above, name) = file.key.rsplit_once('/').unwrap_or(("", &file.key));
        if folder != Some(above) {
            let _ = writeln!(entry, "\n{}/", if above.is_empty() { "." } else { above });
        }
        let _ = write!(entry, "- {name} ({} lines)", file.lines);
        let names = names_of(app, file.id).await?;
        if !names.is_empty() {
            let _ = write!(entry, ": {names}");
        }
        entry.push('\n');
        let (out, back) = neighbours(app, project.id, file.id).await?;
        for (word, list) in [("uses", out), ("used by", back)] {
            if !list.is_empty() {
                let _ = writeln!(entry, "  {word} {list}");
            }
        }
        if file.state == State::Changed {
            let region = file.region.as_deref().unwrap_or("-");
            let _ = writeln!(entry, "  changed since: {region} | {} | {}", file.title, file.summary);
        }
        if told > 0 && text.len() + entry.len() > PART {
            break;
        }
        folder = Some(above);
        text.push_str(&entry);
        told += 1;
    }
    let left = match total - told {
        0 => String::new(),
        left => format!(" Here are {told}, and the other {left} come next."),
    };
    Ok(Some(format!("To describe: {total} files.{left}\n{text}")))
}

/// The names of a file in one line: `struct Tokens (create, list), fn bearer`.
async fn names_of(app: &App, file_id: i64) -> Result<String> {
    let names: Vec<(i64, Option<i64>, String, String)> = sqlx::query_as(
        "SELECT n.id, CASE WHEN n.parent_id <> ?1 THEN n.parent_id END, n.name, n.kind
           FROM nodes n LEFT JOIN nodes parent ON parent.id = n.parent_id
          WHERE n.parent_id = ?1 OR parent.parent_id = ?1
          ORDER BY n.is_public DESC, n.line",
    )
    .bind(file_id)
    .fetch_all(&app.db.read)
    .await?;
    let mut methods: BTreeMap<i64, Vec<&str>> = BTreeMap::new();
    for (_, class, name, _) in &names {
        if let Some(class) = class {
            methods.entry(*class).or_default().push(name.rsplit([':', '.']).next().unwrap_or(name));
        }
    }
    let top: Vec<_> = names.iter().filter(|(_, class, ..)| class.is_none()).collect();
    let mut told: Vec<String> = top
        .iter()
        .take(MAX_NAMES)
        .map(|(id, _, name, kind)| match methods.get(id) {
            Some(methods) => {
                let more = if methods.len() > 10 { ", …" } else { "" };
                format!("{kind} {name} ({}{more})", methods[..methods.len().min(10)].join(", "))
            }
            None => format!("{kind} {name}"),
        })
        .collect();
    if top.len() > MAX_NAMES {
        told.push(format!("and {} more", top.len() - MAX_NAMES));
    }
    Ok(told.join(", "))
}

/// The files a file uses, and those that use it, the most linked first.
async fn neighbours(app: &App, project_id: i64, file_id: i64) -> Result<(String, String)> {
    let mut lists = [String::new(), String::new()];
    // Links join names; `file` is the file of a name, or the file itself.
    for (list, sql) in lists.iter_mut().zip([
        "WITH inside AS (SELECT id FROM nodes WHERE id = ?2 OR parent_id = ?2
                          OR parent_id IN (SELECT id FROM nodes WHERE parent_id = ?2))
         SELECT COALESCE(above.key, parent.key, n.key), COUNT(*) FROM links l
           JOIN nodes n ON n.id = l.to_id
           LEFT JOIN nodes parent ON parent.id = n.parent_id
           LEFT JOIN nodes above ON above.id = parent.parent_id
          WHERE l.project_id = ?1 AND l.from_id IN inside AND l.to_id NOT IN inside
          GROUP BY 1 ORDER BY 2 DESC, 1",
        "WITH inside AS (SELECT id FROM nodes WHERE id = ?2 OR parent_id = ?2
                          OR parent_id IN (SELECT id FROM nodes WHERE parent_id = ?2))
         SELECT COALESCE(above.key, parent.key, n.key), COUNT(*) FROM links l
           JOIN nodes n ON n.id = l.from_id
           LEFT JOIN nodes parent ON parent.id = n.parent_id
           LEFT JOIN nodes above ON above.id = parent.parent_id
          WHERE l.project_id = ?1 AND l.to_id IN inside AND l.from_id NOT IN inside
          GROUP BY 1 ORDER BY 2 DESC, 1",
    ]) {
        let files: Vec<(String, i64)> =
            sqlx::query_as(sql).bind(project_id).bind(file_id).fetch_all(&app.db.read).await?;
        let mut told: Vec<_> = files.iter().take(MAX_NEIGHBOURS).map(|(file, _)| file.clone()).collect();
        if files.len() > MAX_NEIGHBOURS {
            told.push(format!("and {} more", files.len() - MAX_NEIGHBOURS));
        }
        *list = told.join(", ");
    }
    let [out, back] = lists;
    Ok((out, back))
}

/// Regions, where the program begins, what everything else leans on, and what
/// stands out once the files are described.
pub async fn overview(app: &App, project: &Project) -> Result<String> {
    let (files, described, changed) = progress(app, project.id).await?;
    let mut text = format!("{files} files, {described} described, {changed} of them changed since.\n");
    text.push_str(&match project.scanned_at {
        Some(at) => format!(
            "This is how the code was at the scan of {}. What has changed since, only another scan tells.\n",
            written(at)
        ),
        None => "Nobody has scanned it, so it only has what an AI has told.\n".into(),
    });
    text.push_str("\nRegions:\n");
    let regions: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT r.key, r.name, r.summary, COUNT(n.id) FROM regions r
           LEFT JOIN nodes n ON n.region_id = r.id
          WHERE r.project_id = ?1 GROUP BY r.id ORDER BY COUNT(n.id) DESC, r.key",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    for (key, name, summary, count) in regions {
        let _ = writeln!(text, "- {key}: {name}, {count} files. {summary}");
    }
    let entries: Vec<(String, String)> = sqlx::query_as(
        "SELECT key, summary FROM nodes WHERE project_id = ?1 AND is_entry = 1 ORDER BY key LIMIT 20",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    text.push_str("\nBegins at:\n");
    for (key, summary) in entries {
        let _ = writeln!(text, "- {key} {summary}");
    }
    let busiest: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT COALESCE(above.key, parent.key, n.key),
                COALESCE(above.title, parent.title, n.title), COUNT(*)
           FROM links l JOIN nodes n ON n.id = l.to_id
           LEFT JOIN nodes parent ON parent.id = n.parent_id
           LEFT JOIN nodes above ON above.id = parent.parent_id
          WHERE l.project_id = ?1 GROUP BY 1 ORDER BY 3 DESC, 1 LIMIT 12",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    text.push_str("\nUsed most:\n");
    for (key, title, count) in busiest {
        let _ = writeln!(text, "- {key} {title} ({count} links)");
    }
    if described > 0 {
        let _ = write!(text, "\nStands out:\n{}", stands_out(app, project).await?);
    }
    let outside: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT key, language, name, summary FROM nodes WHERE project_id = ?1 AND kind = 'outside' ORDER BY key",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    if !outside.is_empty() {
        text.push_str("\nOutside of the code:\n");
        for (key, kind, name, summary) in outside {
            let _ = writeln!(text, "- {key} ({kind}) {name}. {summary}");
        }
    }
    Ok(text)
}

/// Everything about a region, a file, a name or a thing outside, or nothing if
/// there is none by this key.
pub async fn about(app: &App, project: &Project, key: &str) -> Result<Option<String>> {
    let key = key.trim().trim_start_matches("./");
    let region: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT id, name, summary FROM regions
          WHERE project_id = ?1 AND (key = ?2 OR name = ?2 COLLATE NOCASE) LIMIT 1",
    )
    .bind(project.id)
    .bind(key)
    .fetch_optional(&app.db.read)
    .await?;
    if let Some((id, name, summary)) = region {
        let mut text = format!("{name}: {summary}\n\n");
        let files: Vec<(String, String, String)> =
            sqlx::query_as("SELECT key, title, summary FROM nodes WHERE region_id = ?1 ORDER BY key")
                .bind(id)
                .fetch_all(&app.db.read)
                .await?;
        for (key, title, summary) in files {
            let _ = writeln!(text, "- {key} | {title} | {summary}");
        }
        return Ok(Some(text));
    }

    type Row = (i64, String, String, String, i64, i64, Option<String>);
    let node: Option<Row> = sqlx::query_as(
        "SELECT n.id, n.kind, n.title, n.summary, n.line, n.lines, r.name
           FROM nodes n LEFT JOIN regions r ON r.id = n.region_id WHERE n.project_id = ?1 AND n.key = ?2",
    )
    .bind(project.id)
    .bind(key)
    .fetch_optional(&app.db.read)
    .await?;
    let Some((id, kind, title, summary, line, lines, region)) = node else { return Ok(None) };
    let mut text = format!("{key} ({kind}");
    if lines > 0 {
        let _ = write!(text, ", {lines} lines");
    }
    if line > 0 {
        let _ = write!(text, " from line {line}");
    }
    text.push(')');
    if let Some(region) = region {
        let _ = write!(text, " in {region}");
    }
    let _ = writeln!(text, "\n{title}. {summary}");
    if kind == "file" {
        let _ = writeln!(text, "Names: {}", names_of(app, id).await?);
    }
    let links: Vec<(String, String, String, bool)> = sqlx::query_as(
        "WITH inside AS (SELECT id FROM nodes WHERE id = ?1 OR parent_id = ?1
                          OR parent_id IN (SELECT id FROM nodes WHERE parent_id = ?1))
         SELECT DISTINCT CASE WHEN l.from_id IN inside THEN b.key ELSE a.key END, l.kind, l.label,
                l.from_id IN inside
           FROM links l JOIN nodes a ON a.id = l.from_id JOIN nodes b ON b.id = l.to_id
          WHERE l.project_id = ?2 AND (l.from_id IN inside) <> (l.to_id IN inside)
          ORDER BY 4 DESC, 1 LIMIT 120",
    )
    .bind(id)
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    for (heading, outward) in [("\nFrom here:", true), ("\nTo here:", false)] {
        let mut some = links.iter().filter(|(.., out)| *out == outward).peekable();
        if some.peek().is_some() {
            text.push_str(heading);
            text.push('\n');
        }
        for (other, kind, label, _) in some {
            let _ = writeln!(text, "- {kind} {other} {label}");
        }
    }
    Ok(Some(text))
}

/// Files and names that contain a text, in what they are called or described as.
pub async fn search(app: &App, project: &Project, text: &str) -> Result<String> {
    let wanted = text.trim().replace(['%', '_'], "");
    let found: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT key, kind, title, summary FROM nodes
          WHERE project_id = ?1 AND (key LIKE ?2 OR title LIKE ?2 OR summary LIKE ?2)
          ORDER BY name LIKE ?3 DESC, title LIKE ?2 DESC, kind <> 'file', length(key) LIMIT 30",
    )
    .bind(project.id)
    .bind(format!("%{wanted}%"))
    .bind(format!("{wanted}%"))
    .fetch_all(&app.db.read)
    .await?;
    if found.is_empty() {
        return Ok(format!("Nothing on the map contains {text:?}."));
    }
    let mut list = String::new();
    for (key, kind, title, summary) in found {
        let _ = writeln!(list, "- {key} ({kind}) {title} {summary}");
    }
    Ok(list)
}

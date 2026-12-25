//! Takes in what a scan found.

use std::collections::{HashMap, HashSet};

use super::{Origin, Region, Tx, add_region, folders, place, regions, remove_empty_regions};
use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    projects::Project,
    scan::Outline,
    state::App,
};

const MAX_FILES: usize = 20_000;
const MAX_NAMES: usize = 250_000;
const MAX_LINKS: usize = 1_000_000;
const MAX_KEY: usize = 500;

#[derive(Debug, Default)]
pub struct Taken {
    pub files: usize,
    pub names: usize,
    pub links: usize,
    pub new: usize,
    pub changed: usize,
    pub renamed: usize,
    pub gone: usize,
}

pub(super) fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY && !key.contains(['\n', '\r', '|']) && !key.starts_with('/')
}

fn check(outline: &Outline) -> Result<()> {
    let names: usize = outline.files.iter().map(|file| file.names.len()).sum();
    let links: usize = outline.files.iter().map(|file| file.links.len()).sum();
    if outline.files.is_empty() {
        return Err(Error::bad_request(
            "empty_scan",
            "the scan found no code; run it in the project's own folder",
        ));
    }
    if outline.files.len() > MAX_FILES || names > MAX_NAMES || links > MAX_LINKS {
        return Err(Error::bad_request(
            "too_large",
            format!(
                "this is more than a map can show: {} files with {names} names",
                outline.files.len()
            ),
        ));
    }
    let bad = outline.files.iter().find(|file| !valid_key(&file.path) || file.path.contains('#'));
    if let Some(file) = bad {
        return Err(Error::bad_request(
            "invalid_path",
            format!("{:?} is not a path in a project", file.path),
        ));
    }
    Ok(())
}

pub async fn take(app: &App, caller: &Caller, project: &Project, outline: Outline) -> Result<Taken> {
    caller.must_write()?;
    check(&outline)?;
    let id = project.id;
    let mut tx = app.db.write().await?;
    let known: HashMap<String, String> =
        sqlx::query_as("SELECT key, hash FROM nodes WHERE project_id = ?1 AND kind = 'file'")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
    let mut taken = Taken { files: outline.files.len(), ..Taken::default() };
    taken.renamed = rename(&mut tx, id, &known, &outline).await?;

    let paths: HashSet<&str> = outline.files.iter().map(|file| file.path.as_str()).collect();
    taken.new =
        outline.files.iter().filter(|file| !known.contains_key(&file.path)).count() - taken.renamed;
    taken.gone = known.keys().filter(|path| !paths.contains(path.as_str())).count() - taken.renamed;
    taken.changed = outline
        .files
        .iter()
        .filter(|file| known.get(&file.path).is_some_and(|hash| *hash != file.hash))
        .count();

    store_nodes(&mut tx, id, &outline, &mut taken).await?;
    assign_regions(&mut tx, id).await?;
    remove_empty_regions(&mut tx, id).await?;
    place::lay_out(&mut tx, id, &HashSet::new()).await?;

    let commit: String = outline.commit.chars().filter(char::is_ascii_hexdigit).take(64).collect();
    sqlx::query("UPDATE projects SET commit_id = ?1, scanned_at = ?2, updated_at = ?2 WHERE id = ?3")
        .bind(commit)
        .bind(now_ms())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let files = i64::try_from(taken.files).unwrap_or(i64::MAX);
    activity::note(&mut tx, caller, Some(id), Action::Scanned, "", files).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Map, Some(&project.slug));
    Ok(taken)
}

/// A file that is gone, while another one with the same content is new, has
/// only moved. It keeps its description and its place.
async fn rename(
    tx: &mut Tx,
    project_id: i64,
    known: &HashMap<String, String>,
    outline: &Outline,
) -> Result<usize> {
    let present: HashSet<&str> = outline.files.iter().map(|file| file.path.as_str()).collect();
    let mut gone: HashMap<&str, Vec<&str>> = HashMap::new();
    for (path, hash) in known.iter().filter(|(path, _)| !present.contains(path.as_str())) {
        gone.entry(hash.as_str()).or_default().push(path);
    }
    let mut renamed = 0;
    for file in outline.files.iter().filter(|file| !known.contains_key(&file.path)) {
        let Some(before) = gone.get_mut(file.hash.as_str()).and_then(Vec::pop) else { continue };
        sqlx::query(
            "UPDATE nodes SET key = ?1 || substr(key, length(?2) + 1)
              WHERE project_id = ?3 AND (key = ?2 OR substr(key, 1, length(?2) + 1) = ?2 || '#')",
        )
        .bind(&file.path)
        .bind(before)
        .bind(project_id)
        .execute(&mut **tx)
        .await?;
        renamed += 1;
    }
    Ok(renamed)
}

/// Replaces files, names and scanned links. Everything travels as JSON, so
/// that a thousand rows take one statement. `CROSS JOIN` makes SQLite go through
/// the JSON once and look up each row; left to itself, it goes through all of
/// it for each pair of nodes.
async fn store_nodes(tx: &mut Tx, project_id: i64, outline: &Outline, taken: &mut Taken) -> Result<()> {
    let mut keys = Vec::new();
    let mut files = Vec::new();
    // Names of a file, and names of a class. The class has to be there first.
    let mut names = [Vec::new(), Vec::new()];
    for file in &outline.files {
        keys.push(file.path.clone());
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        files.push((&file.path, name, &file.language, file.lines, &file.hash, file.test, file.entry));
        let own: HashSet<&str> = file.names.iter().map(|name| name.name.as_str()).collect();
        for name in &file.names {
            let key = format!("{}#{}", file.path, name.name);
            if !valid_key(&key) {
                continue;
            }
            let class = name.name.rsplit_once("::").or_else(|| name.name.rsplit_once('.'));
            let class = class.map(|(class, _)| class).filter(|class| own.contains(class));
            let parent =
                class.map_or_else(|| file.path.clone(), |class| format!("{}#{class}", file.path));
            keys.push(key.clone());
            names[usize::from(class.is_some())].push((
                key,
                parent,
                name.kind,
                &name.name,
                name.line,
                name.lines,
                name.public,
            ));
        }
    }
    taken.names = names.iter().map(Vec::len).sum();

    sqlx::query(
        "DELETE FROM nodes WHERE project_id = ?1 AND kind <> 'outside'
            AND key NOT IN (SELECT value FROM json_each(?2))",
    )
    .bind(project_id)
    .bind(serde_json::to_string(&keys)?)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO nodes(project_id, key, kind, name, language, lines, hash, is_test, is_entry)
         SELECT ?1, value->>0, 'file', value->>1, value->>2, value->>3, value->>4, value->>5, value->>6
           FROM json_each(?2) WHERE true
         ON CONFLICT(project_id, key) DO UPDATE SET name = excluded.name, language = excluded.language,
            lines = excluded.lines, hash = excluded.hash, is_test = excluded.is_test,
            is_entry = max(nodes.is_entry, excluded.is_entry)",
    )
    .bind(project_id)
    .bind(serde_json::to_string(&files)?)
    .execute(&mut **tx)
    .await?;
    for names in &names {
        sqlx::query(
            "INSERT INTO nodes(project_id, key, parent_id, kind, name, line, lines, is_public)
             SELECT ?1, value->>0, parent.id, value->>2, value->>3, value->>4, value->>5, value->>6
               FROM json_each(?2)
               CROSS JOIN nodes parent ON parent.project_id = ?1 AND parent.key = value->>1 WHERE true
             ON CONFLICT(project_id, key) DO UPDATE SET parent_id = excluded.parent_id, kind = excluded.kind,
                name = excluded.name, line = excluded.line, lines = excluded.lines,
                is_public = excluded.is_public",
        )
        .bind(project_id)
        .bind(serde_json::to_string(names)?)
        .execute(&mut **tx)
        .await?;
    }

    sqlx::query("DELETE FROM links WHERE project_id = ?1 AND origin = 'scan'")
        .bind(project_id)
        .execute(&mut **tx)
        .await?;
    let links: Vec<_> = outline
        .files
        .iter()
        .flat_map(|file| {
            file.links.iter().map(move |link| {
                let from = if link.from.is_empty() {
                    file.path.clone()
                } else {
                    format!("{}#{}", file.path, link.from)
                };
                (from, &link.to, link.kind)
            })
        })
        .collect();
    let stored = sqlx::query(
        "INSERT OR IGNORE INTO links(project_id, from_id, to_id, kind, origin)
         SELECT ?1, a.id, b.id, value->>2, 'scan' FROM json_each(?2)
          CROSS JOIN nodes a ON a.project_id = ?1 AND a.key = value->>0
          CROSS JOIN nodes b ON b.project_id = ?1 AND b.key = value->>1",
    )
    .bind(project_id)
    .bind(serde_json::to_string(&links)?)
    .execute(&mut **tx)
    .await?;
    taken.links = usize::try_from(stored.rows_affected()).unwrap_or(0);
    Ok(())
}

/// Gives every file a region: the one an AI chose, the one its neighbours are
/// in, or its folder.
async fn assign_regions(tx: &mut Tx, project_id: i64) -> Result<()> {
    let mut known = regions(tx, project_id).await?;
    let files: Vec<(i64, String, Option<i64>)> = sqlx::query_as(
        "SELECT id, key, region_id FROM nodes WHERE project_id = ?1 AND kind = 'file' ORDER BY key",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?;
    let chosen = |region: Option<i64>, known: &[Region]| {
        region.filter(|id| known.iter().any(|one| one.id == *id && one.origin != Origin::Folder))
    };
    // How often each folder has files in each region, for all folders above too.
    let mut around: HashMap<&str, HashMap<i64, usize>> = HashMap::new();
    for (_, path, region) in &files {
        if let Some(region) = chosen(*region, &known) {
            let mut folder = path.as_str();
            while let Some((above, _)) = folder.rsplit_once('/') {
                *around.entry(above).or_default().entry(region).or_default() += 1;
                folder = above;
            }
        }
    }
    let mut assigned = Vec::new();
    let mut left = Vec::new();
    for (id, path, region) in &files {
        if chosen(*region, &known).is_some() {
            continue;
        }
        let mut folder = path.as_str();
        let mut nearest = None;
        while let Some((above, _)) = folder.rsplit_once('/') {
            nearest = around
                .get(above)
                .and_then(|regions| regions.iter().max_by_key(|(id, count)| (**count, -**id)))
                .map(|(region, _)| *region);
            if nearest.is_some() {
                break;
            }
            folder = above;
        }
        match nearest {
            Some(region) => assigned.push((*id, region)),
            None => left.push((*id, path.as_str())),
        }
    }
    let paths: Vec<_> = left.iter().map(|(_, path)| *path).collect();
    for ((id, _), folder) in left.iter().zip(folders::group(&paths)) {
        let key = format!("folder:{folder}");
        let region = match known.iter().find(|region| region.key == key) {
            Some(region) => region.id,
            None => {
                let name = if folder.is_empty() { "Top level" } else { &folder };
                add_region(tx, project_id, &mut known, &key, name, "", Origin::Folder).await?
            }
        };
        assigned.push((*id, region));
    }
    sqlx::query(
        "UPDATE nodes SET region_id = new.region
           FROM (SELECT value->>0 AS id, value->>1 AS region FROM json_each(?1)) new WHERE nodes.id = new.id",
    )
    .bind(serde_json::to_string(&assigned)?)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

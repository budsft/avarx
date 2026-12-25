//! Takes in what an AI says about a project: regions, what each file is for,
//! and links that cannot be read from the code. Lines that cannot be used are
//! told one by one, and the others are kept.

use std::collections::{HashMap, HashSet};

use schemars::JsonSchema;
use serde::Deserialize;

use super::{Origin, Region, Tx, add_region, place, regions, remove_empty_regions};
use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    projects::{Project, slug_of},
    scan::{self, Kind},
    state::App,
};

const MAX_REGIONS: usize = 40;
const MAX_LINES: usize = 3000;

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Description {
    /// The short name of the project.
    pub project: String,
    /// Parts of the project by what they are responsible for: `key | Name | what it is responsible for`.
    /// Example: `sign-in | Sign-in | Keeps accounts, sessions and tokens.` Aim for 4 to 14 in all.
    pub regions: Vec<String>,
    /// What each file is for: `path | region key | Title | one sentence`. Example:
    /// `src/auth/tokens.rs | sign-in | API tokens | Creates, lists and checks the tokens of AIs.`
    /// The title is one to four words. If a changed file still fits its description, write `path | =`.
    pub files: Vec<String>,
    /// Optional, for names whose purpose is not clear from the name: `path#Name | one sentence`.
    pub names: Vec<String>,
    /// Things outside of the code that it talks to: `key | type | Name | one sentence`. Example:
    /// `github | api | GitHub | Issues and alerts of the repositories.`
    pub outside: Vec<String>,
    /// Links that the scan cannot see, such as a page that calls a route, code that reads a table, an
    /// event and who listens to it: `from > to | verb | why`. Both ends are a path, `path#Name` or
    /// `outside:key`. Example: `web/src/api.ts#save > src/routes.rs#save | calls | POST /api/save`
    pub links: Vec<String>,
    /// Paths of files where the program, or a part of it that runs on its own, begins.
    pub entries: Vec<String>,
    /// Takes back what you said before: `from > to` for a link, or `outside:key`.
    pub remove: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Described {
    pub files: usize,
    pub regions: usize,
    pub names: usize,
    pub outside: usize,
    pub links: usize,
    pub removed: usize,
    pub problems: Vec<Problem>,
}

/// A mistake, and the lines it was made in.
#[derive(Debug)]
pub struct Problem {
    pub why: String,
    pub first: String,
    pub lines: usize,
}

impl Described {
    fn refuse(&mut self, line: &str, why: impl Into<String>) {
        let why = why.into();
        match self.problems.iter_mut().find(|problem| problem.why == why) {
            Some(problem) => problem.lines += 1,
            None => {
                let first = line.chars().take(90).collect();
                self.problems.push(Problem { why, first, lines: 1 });
            }
        }
    }
}

/// `a | b | c` in so many parts. The last one keeps what is left, with bars.
fn parts<const COUNT: usize>(line: &str) -> Option<[&str; COUNT]> {
    let parts: Vec<_> = line.splitn(COUNT, '|').map(str::trim).collect();
    parts.try_into().ok()
}

fn shortened(text: &str, letters: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= letters {
        return text;
    }
    let cut: String = text.chars().take(letters - 1).collect();
    format!("{}…", cut.trim_end())
}

/// A key as it is stored, however an AI has written it.
fn tidy(key: &str) -> &str {
    key.trim().trim_matches('`').trim_start_matches("./")
}

/// Files and names by their key, to find what a line means.
struct Known {
    nodes: HashMap<String, i64>,
    /// Paths by the name of the file.
    by_name: HashMap<String, Vec<String>>,
}

impl Known {
    async fn load(tx: &mut Tx, project_id: i64) -> Result<Self> {
        let rows: Vec<(String, i64, String, String)> =
            sqlx::query_as("SELECT key, id, kind, name FROM nodes WHERE project_id = ?1")
                .bind(project_id)
                .fetch_all(&mut **tx)
                .await?;
        let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
        for (key, _, _, name) in rows.iter().filter(|(_, _, kind, _)| kind == "file") {
            by_name.entry(name.clone()).or_default().push(key.clone());
        }
        Ok(Self { nodes: rows.into_iter().map(|(key, id, ..)| (key, id)).collect(), by_name })
    }

    /// The node a key means, or why there is none.
    fn find(&self, key: &str) -> Result<i64, String> {
        let key = tidy(key);
        if let Some(id) = self.nodes.get(key) {
            return Ok(*id);
        }
        let (path, name) = key.split_once('#').map_or((key, None), |(path, name)| (path, Some(name)));
        let file = path.rsplit('/').next().unwrap_or(path);
        let alike: Vec<_> = self
            .by_name
            .get(file)
            .into_iter()
            .flatten()
            .filter(|known| known.ends_with(&format!("/{path}")))
            .collect();
        if let [only] = alike.as_slice() {
            let key = name.map_or_else(|| (*only).clone(), |name| format!("{only}#{name}"));
            if let Some(id) = self.nodes.get(&key) {
                return Ok(*id);
            }
        }
        if let Some(name) = name
            && self.nodes.contains_key(path)
        {
            let start = format!("{path}#");
            let mut names: Vec<_> =
                self.nodes.keys().filter_map(|key| key.strip_prefix(start.as_str())).collect();
            names.sort_unstable();
            names.truncate(12);
            return Err(format!("{path} has no name {name:?}; it has {}", names.join(", ")));
        }
        let similar: Vec<_> =
            self.by_name.get(file).into_iter().flatten().take(3).map(String::as_str).collect();
        Err(if similar.is_empty() {
            format!("there is no {path:?} on the map")
        } else {
            format!("there is no {path:?} on the map; there is {}", similar.join(", "))
        })
    }
}

pub async fn describe(
    app: &App,
    caller: &Caller,
    project: &Project,
    input: &Description,
) -> Result<Described> {
    caller.must_write()?;
    let lists = [
        &input.regions,
        &input.files,
        &input.names,
        &input.outside,
        &input.links,
        &input.entries,
        &input.remove,
    ];
    if lists.iter().map(|list| list.len()).sum::<usize>() > MAX_LINES {
        return Err(Error::bad_request("too_many", format!("send at most {MAX_LINES} lines at once")));
    }
    let id = project.id;
    let mut tx = app.db.write().await?;
    let mut done = Described::default();
    let mut known_regions = regions(&mut tx, id).await?;
    let mut known = Known::load(&mut tx, id).await?;
    // Where no scan is possible, the files and names are those an AI tells about.
    let unscanned = project.scanned_at.is_none();
    let mut added = false;

    describe_regions(&mut tx, id, input, &mut known_regions, &mut done).await?;
    if unscanned {
        add_files(&mut tx, id, input, &mut known).await?;
        added |= add_names(&mut tx, id, input, &mut known).await?;
    }
    let mut moved = describe_files(&mut tx, input, &known, &known_regions, &mut done).await?;
    describe_names(&mut tx, input, &known, &mut done).await?;
    added |= describe_outside(&mut tx, id, input, &mut known, &mut done).await?;
    describe_links(&mut tx, id, input, &known, &mut done).await?;
    for path in &input.entries {
        match known.find(path) {
            Ok(node) => {
                sqlx::query("UPDATE nodes SET is_entry = 1 WHERE id = ?1")
                    .bind(node)
                    .execute(&mut *tx)
                    .await?;
            }
            Err(why) => done.refuse(path, why),
        }
    }
    added |= remove(&mut tx, input, &known, &mut done).await?;
    moved.extend(place_outside(&mut tx, id).await?);

    remove_empty_regions(&mut tx, id).await?;
    if !moved.is_empty() || added {
        place::lay_out(&mut tx, id, &moved).await?;
    }
    if done.files > 0 {
        let count = i64::try_from(done.files).unwrap_or(i64::MAX);
        activity::note(&mut tx, caller, Some(id), Action::Described, "", count).await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Map, Some(&project.slug));
    Ok(done)
}

fn find_region<'a>(regions: &'a [Region], text: &str) -> Option<&'a Region> {
    let key = slug_of(text);
    regions
        .iter()
        .filter(|region| region.origin != Origin::Folder)
        .find(|region| region.key == key || region.name.eq_ignore_ascii_case(text))
}

async fn describe_regions(
    tx: &mut Tx,
    project_id: i64,
    input: &Description,
    known: &mut Vec<Region>,
    done: &mut Described,
) -> Result<()> {
    for line in &input.regions {
        let Some([key, name, summary]) = parts::<3>(line) else {
            done.refuse(line, "write `key | Name | what it is responsible for`");
            continue;
        };
        let (key, name, summary) = (slug_of(key), shortened(name, 40), shortened(summary, 400));
        if key.is_empty() || name.is_empty() {
            done.refuse(line, "a region needs a key and a name");
            continue;
        }
        if let Some(region) = known.iter_mut().find(|region| region.key == key) {
            // What a person has written about it is not written over.
            sqlx::query(
                "UPDATE regions SET name = ?1, summary = ?2 WHERE id = ?3 AND origin <> 'person'",
            )
            .bind(&name)
            .bind(summary)
            .bind(region.id)
            .execute(&mut **tx)
            .await?;
            if region.origin != Origin::Person {
                region.name = name;
            }
        } else if known.iter().filter(|region| region.origin != Origin::Folder).count() >= MAX_REGIONS {
            done.refuse(line, format!("a map has room for {MAX_REGIONS} regions"));
            continue;
        } else {
            add_region(tx, project_id, known, &key, &name, &summary, Origin::Ai).await?;
        }
        done.regions += 1;
    }
    Ok(())
}

async fn add_files(tx: &mut Tx, project_id: i64, input: &Description, known: &mut Known) -> Result<()> {
    for path in input.files.iter().filter_map(|line| parts::<4>(line)).map(|[path, ..]| tidy(path)) {
        if known.nodes.contains_key(path) || !super::take::valid_key(path) || path.contains('#') {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let node = sqlx::query(
            "INSERT INTO nodes(project_id, key, kind, name, language, is_test) VALUES (?1, ?2, 'file', ?3, ?4, ?5)",
        )
        .bind(project_id)
        .bind(path)
        .bind(name)
        .bind(scan::language(path).unwrap_or_default())
        .bind(scan::is_test(path))
        .execute(&mut **tx)
        .await?
        .last_insert_rowid();
        known.nodes.insert(path.to_owned(), node);
        known.by_name.entry(name.to_owned()).or_default().push(path.to_owned());
    }
    Ok(())
}

/// Adds every name that is described or linked, to a file that is there.
async fn add_names(
    tx: &mut Tx,
    project_id: i64,
    input: &Description,
    known: &mut Known,
) -> Result<bool> {
    let ends =
        input.links.iter().filter_map(|line| line.split('|').next()).flat_map(|ends| ends.split('>'));
    let described = input.names.iter().filter_map(|line| line.split('|').next());
    let mut added = false;
    for key in described.chain(ends).map(tidy) {
        let Some((path, name)) = key.split_once('#') else { continue };
        let Some(file) = known.nodes.get(path).copied() else { continue };
        if known.nodes.contains_key(key) || name.is_empty() || !super::take::valid_key(key) {
            continue;
        }
        // The best guess, because most names in capitals are types.
        let kind = if name.starts_with(char::is_uppercase) { Kind::Type } else { Kind::Function };
        let node = sqlx::query(
            "INSERT INTO nodes(project_id, key, parent_id, kind, name, is_public) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        )
        .bind(project_id)
        .bind(key)
        .bind(file)
        .bind(kind)
        .bind(name)
        .execute(&mut **tx)
        .await?
        .last_insert_rowid();
        known.nodes.insert(key.to_owned(), node);
        added = true;
    }
    Ok(added)
}

/// Gives the files that are in another region now.
async fn describe_files(
    tx: &mut Tx,
    input: &Description,
    known: &Known,
    regions: &[Region],
    done: &mut Described,
) -> Result<HashSet<i64>> {
    let mut moved = HashSet::new();
    let now = now_ms();
    for line in &input.files {
        if let Some([path, "="]) = parts::<2>(line) {
            match known.find(path) {
                Ok(node) => {
                    let still = sqlx::query(
                        "UPDATE nodes SET described_at = ?1, described_hash = hash
                          WHERE id = ?2 AND kind = 'file' AND described_at IS NOT NULL",
                    )
                    .bind(now)
                    .bind(node)
                    .execute(&mut **tx)
                    .await?;
                    if still.rows_affected() == 0 {
                        done.refuse(line, "it has no description yet");
                    } else {
                        done.files += 1;
                    }
                }
                Err(why) => done.refuse(line, why),
            }
            continue;
        }
        let Some([path, region, title, summary]) = parts::<4>(line) else {
            done.refuse(line, "write `path | region key | Title | one sentence`");
            continue;
        };
        let node = match known.find(path) {
            Ok(node) => node,
            Err(why) => {
                done.refuse(line, why);
                continue;
            }
        };
        let Some(region) = find_region(regions, region) else {
            let keys: Vec<_> = regions
                .iter()
                .filter(|region| region.origin != Origin::Folder)
                .map(|region| region.key.as_str())
                .collect();
            let there_are = if keys.is_empty() { "none yet".into() } else { keys.join(", ") };
            done.refuse(
                line,
                format!("there is no region {region:?}; add it to `regions` (there are: {there_are})"),
            );
            continue;
        };
        let (title, summary) = (shortened(title, 48), shortened(summary, 400));
        if title.is_empty() || summary.is_empty() {
            done.refuse(line, "a file needs a title and a sentence");
            continue;
        }
        let before: Option<i64> = sqlx::query_scalar("SELECT region_id FROM nodes WHERE id = ?1")
            .bind(node)
            .fetch_one(&mut **tx)
            .await?;
        if before != Some(region.id) {
            moved.insert(node);
        }
        sqlx::query(
            "UPDATE nodes SET region_id = ?1, title = ?2, summary = ?3, described_at = ?4, described_hash = hash
              WHERE id = ?5",
        )
        .bind(region.id)
        .bind(title)
        .bind(summary)
        .bind(now)
        .bind(node)
        .execute(&mut **tx)
        .await?;
        done.files += 1;
    }
    Ok(moved)
}

async fn describe_names(
    tx: &mut Tx,
    input: &Description,
    known: &Known,
    done: &mut Described,
) -> Result<()> {
    for line in &input.names {
        let Some([key, summary]) = parts::<2>(line).filter(|[key, _]| key.contains('#')) else {
            done.refuse(line, "write `path#Name | one sentence`");
            continue;
        };
        match known.find(key) {
            Ok(node) => {
                sqlx::query("UPDATE nodes SET summary = ?1, described_at = ?2 WHERE id = ?3")
                    .bind(shortened(summary, 400))
                    .bind(now_ms())
                    .bind(node)
                    .execute(&mut **tx)
                    .await?;
                done.names += 1;
            }
            Err(why) => done.refuse(line, why),
        }
    }
    Ok(())
}

/// Whether something new is on the map.
async fn describe_outside(
    tx: &mut Tx,
    project_id: i64,
    input: &Description,
    known: &mut Known,
    done: &mut Described,
) -> Result<bool> {
    let mut added = false;
    for line in &input.outside {
        let Some([key, kind, name, summary]) = parts::<4>(line) else {
            done.refuse(line, "write `key | type | Name | one sentence`");
            continue;
        };
        let key = slug_of(key.trim_start_matches("outside:"));
        let name = shortened(name, 48);
        if key.is_empty() || name.is_empty() {
            done.refuse(line, "it needs a key and a name");
            continue;
        }
        let key = format!("outside:{key}");
        added |= !known.nodes.contains_key(&key);
        let node: i64 = sqlx::query_scalar(
            "INSERT INTO nodes(project_id, key, kind, name, language, title, summary, described_at, lines)
             VALUES (?1, ?2, 'outside', ?3, ?4, ?3, ?5, ?6, 120)
             ON CONFLICT(project_id, key) DO UPDATE SET name = excluded.name, language = excluded.language,
                title = excluded.title, summary = excluded.summary, described_at = excluded.described_at
             RETURNING id",
        )
        .bind(project_id)
        .bind(&key)
        .bind(name)
        .bind(shortened(&kind.to_lowercase(), 20))
        .bind(shortened(summary, 400))
        .bind(now_ms())
        .fetch_one(&mut **tx)
        .await?;
        known.nodes.insert(key, node);
        done.outside += 1;
    }
    Ok(added)
}

async fn describe_links(
    tx: &mut Tx,
    project_id: i64,
    input: &Description,
    known: &Known,
    done: &mut Described,
) -> Result<()> {
    for line in &input.links {
        let ends = parts::<3>(line)
            .map(|[ends, verb, why]| (ends, verb, why))
            .or_else(|| parts::<2>(line).map(|[ends, verb]| (ends, verb, "")));
        let Some((ends, verb, why)) = ends else {
            done.refuse(line, "write `from > to | verb | why`");
            continue;
        };
        let Some((from, to)) = ends.split_once('>') else {
            done.refuse(line, "write both ends as `from > to`");
            continue;
        };
        let (from, to) = match (known.find(from), known.find(to)) {
            (Ok(from), Ok(to)) => (from, to),
            (Err(why), _) | (_, Err(why)) => {
                done.refuse(line, why);
                continue;
            }
        };
        let verb: String = verb
            .to_lowercase()
            .chars()
            .filter(|letter| letter.is_alphanumeric() || matches!(letter, ' ' | '-'))
            .take(24)
            .collect();
        if from == to || verb.trim().is_empty() {
            done.refuse(line, "a link needs two different ends and a verb");
            continue;
        }
        sqlx::query(
            "INSERT INTO links(project_id, from_id, to_id, kind, label, origin) VALUES (?1, ?2, ?3, ?4, ?5, 'ai')
             ON CONFLICT(from_id, to_id, kind) DO UPDATE SET label = excluded.label, origin = 'ai'",
        )
        .bind(project_id)
        .bind(from)
        .bind(to)
        .bind(verb.trim())
        .bind(shortened(why, 200))
        .execute(&mut **tx)
        .await?;
        done.links += 1;
    }
    Ok(())
}

/// Whether something is gone from the map.
async fn remove(tx: &mut Tx, input: &Description, known: &Known, done: &mut Described) -> Result<bool> {
    let mut gone = false;
    for line in &input.remove {
        let removed = if let Some((from, to)) = line.split_once('>') {
            match (known.find(from), known.find(to)) {
                (Ok(from), Ok(to)) => {
                    sqlx::query("DELETE FROM links WHERE from_id = ?1 AND to_id = ?2 AND origin = 'ai'")
                        .bind(from)
                        .bind(to)
                        .execute(&mut **tx)
                        .await?
                        .rows_affected()
                }
                _ => 0,
            }
        } else if let Some(node) = known.nodes.get(line.trim()).filter(|_| line.starts_with("outside:"))
        {
            gone = true;
            sqlx::query("DELETE FROM nodes WHERE id = ?1")
                .bind(node)
                .execute(&mut **tx)
                .await?
                .rows_affected()
        } else {
            0
        };
        if removed == 0 {
            done.refuse(line, "there is no link or outside thing like this that an AI added");
        } else {
            done.removed += 1;
        }
    }
    Ok(gone)
}

/// Puts what is outside of the code next to what talks to it most. A folder is
/// only a stand-in, so what lies in one is looked at again. Gives what moved.
async fn place_outside(tx: &mut Tx, project_id: i64) -> Result<Vec<i64>> {
    let unsettled: Vec<(i64, Option<i64>)> = sqlx::query_as(
        "SELECT n.id, n.region_id FROM nodes n LEFT JOIN regions r ON r.id = n.region_id
          WHERE n.project_id = ?1 AND n.kind = 'outside' AND (r.id IS NULL OR r.origin = 'folder')",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?;
    let mut moved = Vec::new();
    for (node, before) in unsettled {
        // The region of a name is that of its file, up to two steps above it.
        let by_links: Option<i64> = sqlx::query_scalar(
            "SELECT r.id FROM links l
               JOIN nodes n ON n.id = CASE WHEN l.from_id = ?1 THEN l.to_id ELSE l.from_id END
               LEFT JOIN nodes above ON above.id = n.parent_id
               LEFT JOIN nodes file ON file.id = above.parent_id
               JOIN regions r ON r.id = COALESCE(n.region_id, above.region_id, file.region_id)
              WHERE l.from_id = ?1 OR l.to_id = ?1
              GROUP BY r.id ORDER BY r.origin = 'folder', COUNT(*) DESC, r.id LIMIT 1",
        )
        .bind(node)
        .fetch_optional(&mut **tx)
        .await?;
        let region = match by_links {
            Some(region) => Some(region),
            None => {
                sqlx::query_scalar(
                    "SELECT r.id FROM nodes n JOIN regions r ON r.id = n.region_id
                      WHERE n.project_id = ?1 AND n.kind = 'file'
                      GROUP BY r.id ORDER BY r.origin = 'folder', COUNT(*) DESC, r.id LIMIT 1",
                )
                .bind(project_id)
                .fetch_optional(&mut **tx)
                .await?
            }
        };
        if region.is_some() && region != before {
            sqlx::query("UPDATE nodes SET region_id = ?1 WHERE id = ?2")
                .bind(region)
                .bind(node)
                .execute(&mut **tx)
                .await?;
            moved.push(node);
        }
    }
    Ok(moved)
}

/// A person corrects what is written about a file, a name or a thing outside.
pub async fn edit_place(
    app: &App,
    caller: &Caller,
    project: &Project,
    id: i64,
    title: &str,
    summary: &str,
) -> Result<()> {
    caller.must_write()?;
    let mut tx = app.db.write().await?;
    let changed = sqlx::query(
        "UPDATE nodes SET title = ?1, summary = ?2, described_at = ?3, described_hash = hash
          WHERE id = ?4 AND project_id = ?5",
    )
    .bind(shortened(title, 48))
    .bind(shortened(summary, 400))
    .bind(now_ms())
    .bind(id)
    .bind(project.id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::not_found("unknown_place", "this is no longer on the map"));
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Map, Some(&project.slug));
    Ok(())
}

/// A person names a region. An AI does not change it after that.
pub async fn edit_region(
    app: &App,
    caller: &Caller,
    project: &Project,
    id: i64,
    name: &str,
    summary: &str,
) -> Result<()> {
    caller.must_write()?;
    let name = shortened(name, 40);
    if name.is_empty() {
        return Err(Error::bad_request("invalid_name", "a region needs a name"));
    }
    let mut tx = app.db.write().await?;
    let changed = sqlx::query(
        "UPDATE regions SET name = ?1, summary = ?2, origin = 'person' WHERE id = ?3 AND project_id = ?4",
    )
    .bind(name)
    .bind(shortened(summary, 400))
    .bind(id)
    .bind(project.id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::not_found("unknown_region", "this region is no longer on the map"));
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Map, Some(&project.slug));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_split_and_the_last_part_keeps_its_bars() {
        assert_eq!(parts::<3>("a | B b | c | d"), Some(["a", "B b", "c | d"]));
        assert_eq!(parts::<3>("a | b"), None);
        assert_eq!(shortened("  one\n two  ", 20), "one two");
        assert_eq!(shortened("one two three", 8), "one two…");
    }
}

//! Skills that Avarx hands to an AI: folders with a `SKILL.md`. Some come with
//! Avarx, and people add their own.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, SqliteConnection, Transaction};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    projects::Project,
    state::App,
    text::must_be_seen,
};

/// A skill as it is handed out.
#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    /// Path and content. The first one is `SKILL.md`.
    pub files: Vec<(String, String)>,
}

/// What Avarx itself can teach.
const BUILT_IN: &[&str] = &[
    include_str!("../skills/vibemap/SKILL.md"),
    include_str!("../skills/vibecheck/SKILL.md"),
    include_str!("../skills/vibesect/SKILL.md"),
    include_str!("../skills/vibeplan/SKILL.md"),
    include_str!("../skills/plan/SKILL.md"),
    include_str!("../skills/routine/SKILL.md"),
    include_str!("../skills/vibedoc/SKILL.md"),
];

pub fn built_in() -> Vec<Skill> {
    BUILT_IN.iter().filter_map(|text| from_markdown(text).ok()).collect()
}

/// Reads the head of a `SKILL.md`, which has to give a name and a description.
pub fn from_markdown(text: &str) -> Result<Skill, String> {
    let head = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .map(|(head, _)| head)
        .ok_or("a SKILL.md begins with a head between two lines of `---`")?;
    let field = |name: &str| {
        let value = head.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let value = value.trim();
        let quoted = value.len() > 1
            && [('"', '"'), ('\'', '\'')]
                .iter()
                .any(|(open, close)| value.starts_with(*open) && value.ends_with(*close));
        Some(if quoted { value[1..value.len() - 1].to_owned() } else { value.to_owned() })
    };
    let name = field("name").filter(|name| is_valid_name(name));
    let name = name.ok_or("the head needs a `name` of small letters, digits and hyphens")?;
    let description =
        field("description").filter(|text| !text.is_empty() && text.chars().count() <= 1024);
    let description =
        description.ok_or("the head needs a `description` of one line, up to 1024 characters")?;
    Ok(Skill { name, description, files: vec![("SKILL.md".into(), text.to_owned())] })
}

fn is_valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
}

impl Skill {
    /// The instructions without the head, for programs that do not know skills.
    pub fn instructions(&self) -> &str {
        let text = self.files.first().map_or("", |(_, text)| text.as_str());
        let body = text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---"));
        body.map_or(text, |(_, body)| body.trim_start_matches('-').trim())
    }
}

/// Programs show no more than this from one server.
const MAX_SKILLS: usize = 100;
const MAX_FILES: usize = 60;
const MAX_LETTERS: usize = 400_000;

/// A skill in the list of the web app.
#[derive(Debug, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct SkillCard {
    pub name: String,
    pub description: String,
    /// It comes with Avarx, and nobody can change it.
    pub built_in: bool,
    /// The slug of the project it is for, if it is not for all.
    pub project: Option<String>,
    pub enabled: bool,
    pub updated_at: Option<i64>,
    pub who: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct SkillFile {
    pub path: String,
    pub content: String,
}

/// A whole skill, to read or to save.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkillText {
    pub project: Option<String>,
    pub enabled: bool,
    /// The first one is `SKILL.md`, whose head has the name and description.
    pub files: Vec<SkillFile>,
    /// When it was last changed. Saving sends back what was read.
    pub updated_at: Option<i64>,
}

pub async fn list(app: &App, caller: &Caller) -> Result<Vec<SkillCard>> {
    let mut cards: Vec<SkillCard> = sqlx::query_as(
        "SELECT s.name, s.description, 0 AS built_in, p.slug AS project, s.enabled, s.updated_at,
                u.username AS who
           FROM skills s LEFT JOIN projects p ON p.id = s.project_id LEFT JOIN users u ON u.id = s.updated_by
          WHERE s.workspace_id = ?1 ORDER BY s.name",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    cards.extend(built_in().into_iter().map(|skill| SkillCard {
        name: skill.name,
        description: skill.description,
        built_in: true,
        project: None,
        enabled: true,
        updated_at: None,
        who: None,
    }));
    Ok(cards)
}

fn unknown(name: &str) -> Error {
    Error::not_found("unknown_skill", format!("there is no skill {name:?}"))
}

/// Finds a skill that people have written, which is one that can be changed.
pub(crate) async fn id_of(app: &App, caller: &Caller, name: &str) -> Result<i64> {
    if built_in().iter().any(|skill| skill.name == name) {
        return Err(Error::bad_request(
            "built_in_skill",
            format!("{name} comes with Avarx, and nobody can change it; write another skill instead"),
        ));
    }
    sqlx::query_scalar("SELECT id FROM skills WHERE workspace_id = ?1 AND name = ?2")
        .bind(caller.workspace_id)
        .bind(name)
        .fetch_optional(&app.db.read)
        .await?
        .ok_or_else(|| unknown(name))
}

/// A skill of these people, or one that comes with Avarx.
pub async fn read(app: &App, caller: &Caller, name: &str) -> Result<SkillText> {
    if let Some(skill) = built_in().into_iter().find(|skill| skill.name == name) {
        let files = skill.files.into_iter().map(|(path, content)| SkillFile { path, content });
        return Ok(SkillText { project: None, enabled: true, files: files.collect(), updated_at: None });
    }
    let id = id_of(app, caller, name).await?;
    let (project, enabled, updated_at): (Option<String>, bool, i64) = sqlx::query_as(
        "SELECT p.slug, s.enabled, s.updated_at FROM skills s LEFT JOIN projects p ON p.id = s.project_id
          WHERE s.id = ?1",
    )
    .bind(id)
    .fetch_one(&app.db.read)
    .await?;
    let files = files_of(&mut *app.db.read.acquire().await?, id).await?;
    Ok(SkillText { project, enabled, files, updated_at: Some(updated_at) })
}

async fn files_of(connection: &mut SqliteConnection, id: i64) -> Result<Vec<SkillFile>> {
    Ok(sqlx::query_as(
        "SELECT path, content FROM skill_files WHERE skill_id = ?1 ORDER BY path <> 'SKILL.md', path",
    )
    .bind(id)
    .fetch_all(connection)
    .await?)
}

/// Adds a skill, or replaces the one of this name. Gives the name it has now.
pub async fn save(app: &App, caller: &Caller, name: Option<&str>, text: &SkillText) -> Result<String> {
    caller.must_steer()?;
    let id = match name {
        Some(name) => Some(id_of(app, caller, name).await?),
        None => None,
    };
    let mut tx = app.db.write().await?;
    let name = store(&mut tx, caller, id, text).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Skills, None);
    Ok(name)
}

/// Reads and checks a skill that somebody wrote.
pub fn checked(text: &SkillText) -> Result<Skill> {
    let invalid = |message: String| Error::bad_request("invalid_skill", message);
    let main = text.files.iter().find(|file| file.path == "SKILL.md");
    let main = main.ok_or_else(|| invalid("a skill needs a file SKILL.md".into()))?;
    let skill = from_markdown(&main.content.replace("\r\n", "\n")).map_err(invalid)?;
    // The web app writes new ones at `/skills/new`.
    if skill.name == "new" || built_in().iter().any(|known| known.name == skill.name) {
        return Err(invalid(format!("the name {} is taken by Avarx; choose another one", skill.name)));
    }
    if text.files.len() > MAX_FILES
        || text.files.iter().map(|file| file.content.len()).sum::<usize>() > MAX_LETTERS
    {
        return Err(invalid(format!(
            "a skill has room for {MAX_FILES} files and {MAX_LETTERS} characters"
        )));
    }
    match text.files.iter().find(|file| !is_valid_path(&file.path)) {
        Some(file) => Err(invalid(format!("{:?} is not a path inside of a skill", file.path))),
        None => Ok(skill),
    }
}

/// Programs put these below `skill://name/`, and some into a folder.
fn is_valid_path(path: &str) -> bool {
    path.len() <= 200
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
        && !path.contains(['\\', '?', '#', '%', ':'])
        && !path.chars().any(char::is_control)
}

pub(crate) async fn store(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    id: Option<i64>,
    text: &SkillText,
) -> Result<String> {
    let skill = checked(text)?;
    let project_id: Option<i64> = match &text.project {
        Some(slug) => Some(
            sqlx::query_scalar("SELECT id FROM projects WHERE workspace_id = ?1 AND slug = ?2")
                .bind(caller.workspace_id)
                .bind(slug)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or_else(|| {
                    Error::bad_request("invalid_skill", format!("there is no project {slug:?}"))
                })?,
        ),
        None => None,
    };
    let taken: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM skills WHERE workspace_id = ?1 AND name = ?2 AND id IS NOT ?3",
    )
    .bind(caller.workspace_id)
    .bind(&skill.name)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    if taken.is_some() {
        return Err(Error::conflict("skill_exists", format!("there is a skill {} already", skill.name)));
    }
    let now = now_ms();
    let id = match id {
        Some(id) => {
            let stored: Option<i64> = sqlx::query_scalar("SELECT updated_at FROM skills WHERE id = ?1")
                .bind(id)
                .fetch_optional(&mut **tx)
                .await?;
            must_be_seen(stored, text.updated_at)?;
            sqlx::query(
                "UPDATE skills SET project_id = ?1, name = ?2, description = ?3, enabled = ?4,
                        updated_at = ?5, updated_by = ?6 WHERE id = ?7",
            )
            .bind(project_id)
            .bind(&skill.name)
            .bind(&skill.description)
            .bind(text.enabled)
            .bind(now)
            .bind(caller.user_id)
            .bind(id)
            .execute(&mut **tx)
            .await?;
            id
        }
        None => {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM skills WHERE workspace_id = ?1")
                .bind(caller.workspace_id)
                .fetch_one(&mut **tx)
                .await?;
            if usize::try_from(count).unwrap_or(0) + BUILT_IN.len() >= MAX_SKILLS {
                return Err(Error::bad_request(
                    "too_many_skills",
                    format!("an AI sees at most {MAX_SKILLS} skills; delete one that nobody needs"),
                ));
            }
            sqlx::query(
                "INSERT INTO skills(workspace_id, project_id, name, description, enabled, created_at,
                                    updated_at, updated_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)",
            )
            .bind(caller.workspace_id)
            .bind(project_id)
            .bind(&skill.name)
            .bind(&skill.description)
            .bind(text.enabled)
            .bind(now)
            .bind(caller.user_id)
            .execute(&mut **tx)
            .await?
            .last_insert_rowid()
        }
    };
    sqlx::query("DELETE FROM skill_files WHERE skill_id = ?1").bind(id).execute(&mut **tx).await?;
    for file in &text.files {
        sqlx::query("INSERT OR REPLACE INTO skill_files(skill_id, path, content) VALUES (?1, ?2, ?3)")
            .bind(id)
            .bind(&file.path)
            .bind(file.content.replace("\r\n", "\n"))
            .execute(&mut **tx)
            .await?;
    }
    activity::note(tx, caller, project_id, Action::ChangedSkill, &skill.name, 1).await?;
    Ok(skill.name)
}

/// Puts another `SKILL.md` into a skill, and leaves everything else.
pub(crate) async fn store_main(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    id: i64,
    main: &str,
) -> Result<String> {
    let (project, enabled, updated_at): (Option<String>, bool, i64) = sqlx::query_as(
        "SELECT p.slug, s.enabled, s.updated_at FROM skills s LEFT JOIN projects p ON p.id = s.project_id
          WHERE s.id = ?1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    let mut files = files_of(tx, id).await?;
    files.retain(|file| file.path != "SKILL.md");
    files.insert(0, SkillFile { path: "SKILL.md".into(), content: main.into() });
    let text = SkillText { project, enabled, files, updated_at: Some(updated_at) };
    store(tx, caller, Some(id), &text).await
}

pub async fn remove(app: &App, caller: &Caller, name: &str) -> Result<()> {
    caller.must_steer()?;
    let id = id_of(app, caller, name).await?;
    let mut tx = app.db.write().await?;
    sqlx::query("DELETE FROM skills WHERE id = ?1").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM suggestions WHERE target = 'skill' AND target_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Skills, None);
    app.events.send(caller, Topic::Suggestions, None);
    Ok(())
}

/// Every skill an AI can use: its people's own ones first. Those for a single
/// project say so, because a program does not tell where it is working.
pub async fn offered(app: &App, caller: &Caller) -> Result<Vec<Skill>> {
    let rows: Vec<(i64, String, String, Option<String>)> = sqlx::query_as(
        "SELECT s.id, s.name, s.description, p.name FROM skills s LEFT JOIN projects p ON p.id = s.project_id
          WHERE s.workspace_id = ?1 AND s.enabled = 1 ORDER BY s.name",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    let mut skills = Vec::with_capacity(rows.len() + BUILT_IN.len());
    let mut connection = app.db.read.acquire().await?;
    for (id, name, description, project) in rows {
        let description = match project {
            Some(project) => format!("Only for the project {project}. {description}"),
            None => description,
        };
        let files = files_of(&mut connection, id).await?;
        let files = files.into_iter().map(|file| (file.path, file.content)).collect();
        skills.push(Skill { name, description, files });
    }
    skills.extend(built_in());
    Ok(skills)
}

/// Name and description of what these people wrote for a project, or for all.
pub async fn written_for(
    app: &App,
    caller: &Caller,
    project: Option<&Project>,
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT name, description FROM skills WHERE workspace_id = ?1 AND enabled = 1
            AND (project_id IS NULL OR project_id = ?2) ORDER BY name",
    )
    .bind(caller.workspace_id)
    .bind(project.map(|project| project.id))
    .fetch_all(&app.db.read)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_skill_can_be_read() {
        let skills = built_in();
        assert_eq!(skills.len(), BUILT_IN.len());
        for skill in skills {
            assert!(skill.instructions().starts_with("# "), "{}", skill.name);
            assert!(!skill.description.contains(": "), "{} has a head that is not YAML", skill.name);
            assert!(skill.description.contains("Use when"), "{} does not say when", skill.name);
        }
    }

    #[test]
    fn the_head_says_what_a_skill_is() {
        let skill =
            from_markdown("---\nname: tidy-up\ndescription: \"Tidies: up.\"\n---\n\n# Tidy\n").unwrap();
        assert_eq!((skill.name.as_str(), skill.description.as_str()), ("tidy-up", "Tidies: up."));
        assert_eq!(skill.instructions(), "# Tidy");
        for bad in ["# Tidy", "---\nname: Tidy Up\ndescription: x\n---\n", "---\nname: tidy\n---\n"] {
            assert!(from_markdown(bad).is_err(), "{bad}");
        }
    }
}

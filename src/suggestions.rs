//! What an AI would like to change about the texts that steer every AI. It
//! writes the new text, and a person decides.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, Transaction};

use crate::{
    activity::{self, Action},
    auth::Caller,
    clock::now_ms,
    error::{Error, Result},
    events::Topic,
    plans::{self, PlanText},
    projects::{self, Project, Whereabouts},
    routines::{self, Every, RoutineText},
    rules,
    skills::{self, SkillFile, SkillText},
    state::App,
    text::{Edit, edited},
    words::words,
};

/// More than this would not be read by anybody.
const MAX_OPEN: i64 = 50;

words! {
    /// What can be suggested to.
    Target { Rules = "rules", Skill = "skill", Plan = "plan", Routine = "routine" }
}

/// What an AI sends.
#[derive(Debug, Default)]
pub struct Idea<'a> {
    pub project: Option<&'a str>,
    /// The name of a skill or routine or the number of a plan, or nothing for a
    /// new one.
    pub which: Option<&'a str>,
    pub title: Option<&'a str>,
    pub body: Option<&'a str>,
    pub edits: &'a [Edit],
    /// How often a new routine is due.
    pub every: Option<Every>,
    pub reason: &'a str,
}

/// A suggestion next to the text as it is now.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: i64,
    pub target: Target,
    /// Slug and name.
    pub project: Option<(String, String)>,
    /// The skill, plan or routine it would change, or nothing for a new one.
    pub which: Option<String>,
    pub title: String,
    pub body: String,
    pub current: String,
    /// The text has been changed since this was suggested.
    pub is_old: bool,
    pub reason: String,
    pub created_at: i64,
    pub who: Option<String>,
    pub via: String,
}

/// What a person makes of a suggestion. They may correct it first.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub body: String,
}

/// What is suggested to: the present text, and how to find it again.
struct Subject {
    project: Option<Project>,
    target_id: Option<i64>,
    title: String,
    current: String,
}

async fn subject(app: &App, caller: &Caller, target: Target, idea: &Idea<'_>) -> Result<Subject> {
    let whereabouts = Whereabouts { project: idea.project, ..Whereabouts::default() };
    let project = projects::recognise(app, caller, &whereabouts).await?;
    let title = idea.title.map(str::trim).filter(|title| !title.is_empty());
    match target {
        Target::Rules => {
            let title = match &project {
                Some(project) => format!("Rules for {}", project.name),
                None => "Rules for every project".into(),
            };
            let current = rules::read(app, caller, project.as_ref()).await?.body;
            Ok(Subject { project, target_id: None, title, current })
        }
        Target::Skill => {
            let Some(name) = idea.which else {
                return Ok(Subject {
                    project,
                    target_id: None,
                    title: String::new(),
                    current: String::new(),
                });
            };
            let target_id = Some(skills::id_of(app, caller, name).await?);
            let text = skills::read(app, caller, name).await?;
            let current = text.files.into_iter().next().map(|file| file.content).unwrap_or_default();
            Ok(Subject { project, target_id, title: name.to_owned(), current })
        }
        Target::Plan => {
            let project = project
                .ok_or_else(|| Error::bad_request("no_project", "say in which project the plan is"))?;
            let Some(which) = idea.which else {
                let title =
                    title.ok_or_else(|| Error::bad_request("no_title", "a new plan needs a `title`"))?;
                let title = title.to_owned();
                return Ok(Subject {
                    project: Some(project),
                    target_id: None,
                    title,
                    current: String::new(),
                });
            };
            let id = which
                .trim()
                .parse()
                .map_err(|_| Error::bad_request("unknown_plan", "`which` is the number of the plan"))?;
            let plan = plans::read(app, &project, id).await?;
            let title = title.map_or(plan.title, ToOwned::to_owned);
            Ok(Subject { project: Some(project), target_id: Some(id), title, current: plan.body })
        }
        Target::Routine => {
            let Some(name) = idea.which else {
                let title = title
                    .ok_or_else(|| Error::bad_request("no_title", "a new routine needs a `title`"))?;
                let title = title.to_owned();
                return Ok(Subject { project: None, target_id: None, title, current: String::new() });
            };
            let (id, name, current) = routines::id_and_body(app, caller, name).await?;
            Ok(Subject { project: None, target_id: Some(id), title: name, current })
        }
    }
}

/// Keeps a suggestion for a person. The same AI suggesting again to the same
/// text replaces what it said before.
pub async fn suggest(app: &App, caller: &Caller, target: Target, idea: &Idea<'_>) -> Result<bool> {
    caller.must_write()?;
    let reason = idea.reason.trim();
    if reason.is_empty() || reason.chars().count() > 1_000 {
        return Err(Error::bad_request("no_reason", "give a `reason` in one or two sentences"));
    }
    let subject = subject(app, caller, target, idea).await?;
    let body = match idea.body {
        Some(body) => plans::untold(body),
        None if idea.edits.is_empty() => {
            return Err(Error::bad_request("no_text", "give the whole text as `body`, or `edits`"));
        }
        None => {
            let quoted: Vec<Edit> = idea
                .edits
                .iter()
                .map(|edit| Edit { old: plans::untold(&edit.old), new: plans::untold(&edit.new) })
                .collect();
            edited(&subject.current, &quoted)?
        }
    };
    if body.trim() == subject.current.trim() {
        return Err(Error::bad_request("no_change", "that is what the text says already"));
    }
    // A new skill is called what its head says.
    let title = if target == Target::Skill { checked_skill(&body)?.name } else { subject.title };
    let project_id = subject.project.as_ref().map(|project| project.id);

    let mut tx = app.db.write().await?;
    let replaced = sqlx::query(
        "DELETE FROM suggestions WHERE workspace_id = ?1 AND state = 'open' AND target = ?2
            AND target_id IS ?3 AND project_id IS ?4 AND user_id = ?5 AND via = ?6
            AND (?3 IS NOT NULL OR title = ?7)",
    )
    .bind(caller.workspace_id)
    .bind(target)
    .bind(subject.target_id)
    .bind(project_id)
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(&title)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    let open: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM suggestions WHERE workspace_id = ?1 AND state = 'open'",
    )
    .bind(caller.workspace_id)
    .fetch_one(&mut *tx)
    .await?;
    if open >= MAX_OPEN {
        return Err(Error::bad_request(
            "too_many_suggestions",
            format!("{open} suggestions are waiting already; ask the person to decide on them first"),
        ));
    }
    sqlx::query(
        "INSERT INTO suggestions(workspace_id, project_id, target, target_id, title, body, every, based_on,
                                 reason, created_at, user_id, via)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )
    .bind(caller.workspace_id)
    .bind(project_id)
    .bind(target)
    .bind(subject.target_id)
    .bind(&title)
    .bind(&body)
    .bind(idea.every.unwrap_or(Every::Asked))
    .bind(&subject.current)
    .bind(reason)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(caller.via())
    .execute(&mut *tx)
    .await?;
    if !replaced {
        activity::note(&mut tx, caller, project_id, Action::Suggested, &title, 1).await?;
    }
    tx.commit().await?;
    app.events.send(caller, Topic::Suggestions, None);
    Ok(replaced)
}

fn checked_skill(body: &str) -> Result<skills::Skill> {
    let main = SkillFile { path: "SKILL.md".into(), content: body.into() };
    skills::checked(&SkillText { project: None, enabled: true, files: vec![main], updated_at: None })
}

#[derive(FromRow)]
struct Row {
    id: i64,
    target: Target,
    target_id: Option<i64>,
    project_id: Option<i64>,
    slug: Option<String>,
    project_name: Option<String>,
    title: String,
    body: String,
    based_on: String,
    reason: String,
    created_at: i64,
    who: Option<String>,
    via: String,
}

/// Everything that waits for a decision, the oldest first.
pub async fn open(app: &App, caller: &Caller) -> Result<Vec<Suggestion>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.id, s.target, s.target_id, s.project_id, p.slug, p.name AS project_name, s.title, s.body,
                s.based_on, s.reason, s.created_at, u.username AS who, s.via
           FROM suggestions s LEFT JOIN projects p ON p.id = s.project_id LEFT JOIN users u ON u.id = s.user_id
          WHERE s.workspace_id = ?1 AND s.state = 'open' ORDER BY s.created_at",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    let mut suggestions = Vec::with_capacity(rows.len());
    for row in rows {
        // The present text, and the address of what it belongs to.
        let present = match (row.target, row.target_id) {
            (Target::Rules, _) => {
                sqlx::query_as("SELECT body, '' FROM rules WHERE workspace_id = ?1 AND project_id IS ?2")
                    .bind(caller.workspace_id)
                    .bind(row.project_id)
            }
            (_, None) => sqlx::query_as("SELECT '', ''"),
            (Target::Skill, Some(id)) => sqlx::query_as(
                "SELECT f.content, s.name FROM skills s JOIN skill_files f ON f.skill_id = s.id
                  WHERE s.id = ?1 AND f.path = 'SKILL.md'",
            )
            .bind(id),
            (Target::Plan, Some(id)) => {
                sqlx::query_as("SELECT body, CAST(id AS TEXT) FROM plans WHERE id = ?1").bind(id)
            }
            (Target::Routine, Some(id)) => {
                sqlx::query_as("SELECT body, slug FROM routines WHERE id = ?1").bind(id)
            }
        };
        let (current, which): (String, String) =
            present.fetch_optional(&app.db.read).await?.unwrap_or_default();
        suggestions.push(Suggestion {
            id: row.id,
            target: row.target,
            project: row.slug.zip(row.project_name),
            which: Some(which).filter(|which| !which.is_empty()),
            title: row.title,
            body: row.body,
            is_old: current != row.based_on,
            current,
            reason: row.reason,
            created_at: row.created_at,
            who: row.who,
            via: row.via,
        });
    }
    Ok(suggestions)
}

pub async fn count(app: &App, caller: &Caller) -> Result<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM suggestions WHERE workspace_id = ?1 AND state = 'open'")
        .bind(caller.workspace_id)
        .fetch_one(&app.db.read)
        .await?)
}

/// Makes the change, with the text as the person left it.
pub async fn accept(app: &App, caller: &Caller, id: i64, decision: &Decision) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    let found = decided(&mut tx, caller, id, "accepted").await?;
    let topic = match (found.target, found.target_id) {
        (Target::Rules, _) => {
            rules::store(&mut tx, caller, found.project_id, &decision.body).await?;
            Topic::Rules
        }
        (Target::Skill, Some(id)) => {
            skills::store_main(&mut tx, caller, id, &decision.body).await?;
            Topic::Skills
        }
        (Target::Skill, None) => {
            let main = SkillFile { path: "SKILL.md".into(), content: decision.body.clone() };
            let project = found.slug.clone();
            let text = SkillText { project, enabled: true, files: vec![main], updated_at: None };
            skills::store(&mut tx, caller, None, &text).await?;
            Topic::Skills
        }
        (Target::Plan, plan_id) => {
            let project_id = found.project_id.ok_or(Error::Internal)?;
            let updated_at = sqlx::query_scalar("SELECT updated_at FROM plans WHERE id = ?1")
                .bind(plan_id)
                .fetch_optional(&mut *tx)
                .await?;
            let (title, body) = (found.title.clone(), decision.body.clone());
            let text = PlanText { title, body, draft: false, updated_at };
            plans::store(&mut tx, caller, project_id, plan_id, &text).await?;
            Topic::Plans
        }
        (Target::Routine, Some(id)) => {
            routines::store_body(&mut tx, caller, id, &decision.body).await?;
            Topic::Routines
        }
        (Target::Routine, None) => {
            let text = RoutineText {
                name: found.title.clone(),
                body: decision.body.clone(),
                every: found.every,
                enabled: true,
                projects: None,
                updated_at: None,
            };
            routines::store(&mut tx, caller, None, &text).await?;
            Topic::Routines
        }
    };
    activity::note(&mut tx, caller, found.project_id, Action::Accepted, &found.title, 1).await?;
    tx.commit().await?;
    app.events.send(caller, topic, found.slug.as_deref());
    app.events.send(caller, Topic::Suggestions, None);
    Ok(())
}

pub async fn decline(app: &App, caller: &Caller, id: i64) -> Result<()> {
    caller.must_steer()?;
    let mut tx = app.db.write().await?;
    decided(&mut tx, caller, id, "declined").await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Suggestions, None);
    Ok(())
}

#[derive(FromRow)]
struct Decided {
    target: Target,
    target_id: Option<i64>,
    project_id: Option<i64>,
    slug: Option<String>,
    title: String,
    every: Every,
}

/// Closes a suggestion that is still open, and gives what it was about.
async fn decided(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    id: i64,
    state: &str,
) -> Result<Decided> {
    let closed = sqlx::query(
        "UPDATE suggestions SET state = ?1, decided_at = ?2, decided_by = ?3
          WHERE id = ?4 AND workspace_id = ?5 AND state = 'open'",
    )
    .bind(state)
    .bind(now_ms())
    .bind(caller.user_id)
    .bind(id)
    .bind(caller.workspace_id)
    .execute(&mut **tx)
    .await?;
    if closed.rows_affected() == 0 {
        return Err(Error::not_found("unknown_suggestion", "this suggestion is not open any more"));
    }
    Ok(sqlx::query_as(
        "SELECT s.target, s.target_id, s.project_id, p.slug, s.title, s.every FROM suggestions s
           LEFT JOIN projects p ON p.id = s.project_id WHERE s.id = ?1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}

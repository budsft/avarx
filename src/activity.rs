//! Who did what lately, for the front page.

use serde::Serialize;
use sqlx::{Sqlite, Transaction};

use crate::{
    auth::Caller,
    clock::{MINUTE, now_ms},
    error::Result,
    state::App,
    words::words,
};

/// The same work within this time is one line: a map is described in parts.
const SAME_WORK: i64 = 30 * MINUTE;

words! {
    Action {
        AddedProject = "added-project",
        Scanned = "scanned",
        Described = "described",
        Wrote = "wrote",
        ChangedRules = "changed-rules",
        ChangedSkill = "changed-skill",
        ChangedRoutine = "changed-routine",
        Suggested = "suggested",
        Accepted = "accepted",
        AddedPlan = "added-plan",
        FinishedSteps = "finished-steps",
        FinishedPlan = "finished-plan",
        Collected = "collected",
        TookPiece = "took-piece",
        Reported = "reported",
        Advised = "advised",
        FollowedAdvice = "followed-advice",
        DroppedAdvice = "dropped-advice",
        Joined = "joined",
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Activity {
    pub id: i64,
    /// Slug and name of the project, if it is about one.
    pub project: Option<(String, String)>,
    pub who: Option<String>,
    /// The token it was done with, or nothing for the browser.
    pub via: String,
    pub action: Action,
    pub subject: String,
    pub count: i64,
    pub at: i64,
}

/// Notes something in the same transaction that did it.
pub async fn note(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    project_id: Option<i64>,
    action: Action,
    subject: &str,
    count: i64,
) -> Result<()> {
    let now = now_ms();
    let last: Option<(i64, Action, String, i64, i64)> = sqlx::query_as(
        "SELECT id, action, subject, count, at FROM activity
          WHERE workspace_id = ?1 AND project_id IS ?2 AND user_id = ?3 AND via = ?4
          ORDER BY at DESC, id DESC LIMIT 1",
    )
    .bind(caller.workspace_id)
    .bind(project_id)
    .bind(caller.user_id)
    .bind(caller.via())
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((id, last_action, last_subject, last_count, at)) = last
        && last_action == action
        && last_subject == subject
        && now - at < SAME_WORK
    {
        // Another scan counts the same files again.
        let count = if action == Action::Scanned { count } else { last_count + count };
        sqlx::query("UPDATE activity SET count = ?1, at = ?2 WHERE id = ?3")
            .bind(count)
            .bind(now)
            .bind(id)
            .execute(&mut **tx)
            .await?;
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO activity(workspace_id, project_id, user_id, via, action, subject, count, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(caller.workspace_id)
    .bind(project_id)
    .bind(caller.user_id)
    .bind(caller.via())
    .bind(action)
    .bind(subject)
    .bind(count)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn recent(app: &App, caller: &Caller, project: Option<&str>) -> Result<Vec<Activity>> {
    type Row = (i64, Option<String>, Option<String>, Option<String>, String, Action, String, i64, i64);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT a.id, p.slug, p.name, u.username, a.via, a.action, a.subject, a.count, a.at
           FROM activity a
           LEFT JOIN projects p ON p.id = a.project_id
           LEFT JOIN users u ON u.id = a.user_id
          WHERE a.workspace_id = ?1 AND (?2 IS NULL OR p.slug = ?2)
          ORDER BY a.at DESC, a.id DESC LIMIT 30",
    )
    .bind(caller.workspace_id)
    .bind(project)
    .fetch_all(&app.db.read)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, slug, name, who, via, action, subject, count, at)| Activity {
            id,
            project: slug.zip(name),
            who,
            via,
            action,
            subject,
            count,
            at,
        })
        .collect())
}

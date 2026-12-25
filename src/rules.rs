//! What every AI has to follow: an AGENTS.md for all projects, and one for
//! each. Only people write them.

use serde::Serialize;
use sqlx::{FromRow, Sqlite, Transaction};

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

const MAX_LETTERS: usize = 60_000;

#[derive(Debug, Default, FromRow, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub body: String,
    pub updated_at: Option<i64>,
    pub who: Option<String>,
}

/// The rules of a project, or without one those for all of them.
pub async fn read(app: &App, caller: &Caller, project: Option<&Project>) -> Result<Rules> {
    let rules = sqlx::query_as(
        "SELECT r.body, r.updated_at, u.username AS who FROM rules r LEFT JOIN users u ON u.id = r.updated_by
          WHERE r.workspace_id = ?1 AND r.project_id IS ?2",
    )
    .bind(caller.workspace_id)
    .bind(project.map(|project| project.id))
    .fetch_optional(&app.db.read)
    .await?;
    Ok(rules.unwrap_or_default())
}

/// Saves the rules, unless they have changed since `seen`.
pub async fn save(
    app: &App,
    caller: &Caller,
    project: Option<&Project>,
    body: &str,
    seen: Option<i64>,
) -> Result<()> {
    caller.must_steer()?;
    let project_id = project.map(|project| project.id);
    let mut tx = app.db.write().await?;
    let stored: Option<i64> =
        sqlx::query_scalar("SELECT updated_at FROM rules WHERE workspace_id = ?1 AND project_id IS ?2")
            .bind(caller.workspace_id)
            .bind(project_id)
            .fetch_optional(&mut *tx)
            .await?;
    must_be_seen(stored, seen)?;
    store(&mut tx, caller, project_id, body).await?;
    tx.commit().await?;
    app.events.send(caller, Topic::Rules, project.map(|project| project.slug.as_str()));
    Ok(())
}

pub(crate) async fn store(
    tx: &mut Transaction<'static, Sqlite>,
    caller: &Caller,
    project_id: Option<i64>,
    body: &str,
) -> Result<()> {
    if body.chars().count() > MAX_LETTERS {
        return Err(Error::bad_request(
            "too_long",
            format!("keep the rules under {MAX_LETTERS} characters; an AI reads them every time"),
        ));
    }
    sqlx::query("DELETE FROM rules WHERE workspace_id = ?1 AND project_id IS ?2")
        .bind(caller.workspace_id)
        .bind(project_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO rules(workspace_id, project_id, body, updated_at, updated_by) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(caller.workspace_id)
    .bind(project_id)
    .bind(body.replace("\r\n", "\n").trim())
    .bind(now_ms())
    .bind(caller.user_id)
    .execute(&mut **tx)
    .await?;
    activity::note(tx, caller, project_id, Action::ChangedRules, "", 1).await
}

/// Everything that holds in a project, as one text for an AI. Nothing if
/// nobody has written any rules.
pub async fn told(app: &App, caller: &Caller, project: Option<&Project>) -> Result<String> {
    let mut parts = Vec::new();
    let all = read(app, caller, None).await?;
    if !all.body.is_empty() {
        parts.push(format!("# Rules for every project\n\n{}", all.body));
    }
    if let Some(project) = project {
        let own = read(app, caller, Some(project)).await?;
        if !own.body.is_empty() {
            parts.push(format!("# Rules for {}\n\n{}", project.name, own.body));
        }
    }
    Ok(parts.join("\n\n"))
}

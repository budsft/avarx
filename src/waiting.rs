//! What waits for a person, for the front page and the marks on the menu.

use serde::Serialize;

use crate::{
    auth::Caller,
    error::Result,
    routines::{self, Attention},
    state::App,
    suggestions,
};

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Waiting {
    /// How many suggestions nobody has decided on.
    pub suggestions: i64,
    pub blocked: Vec<BlockedStep>,
    /// What came up in a routine.
    pub attention: Vec<Attention>,
}

/// A step that an AI could not do.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct BlockedStep {
    pub id: i64,
    /// Slug and name.
    pub project: (String, String),
    pub plan: i64,
    pub text: String,
    pub note: String,
}

pub async fn read(app: &App, caller: &Caller) -> Result<Waiting> {
    let suggestions = suggestions::count(app, caller).await?;
    let blocked: Vec<(i64, String, String, i64, String, String)> = sqlx::query_as(
        "SELECT s.id, p.slug, p.name, s.plan_id, s.text, s.note
           FROM steps s JOIN plans l ON l.id = s.plan_id JOIN projects p ON p.id = l.project_id
          WHERE p.workspace_id = ?1 AND s.state = 'blocked' AND l.state <> 'done'
          ORDER BY s.updated_at DESC LIMIT 20",
    )
    .bind(caller.workspace_id)
    .fetch_all(&app.db.read)
    .await?;
    let blocked = blocked
        .into_iter()
        .map(|(id, slug, name, plan, text, note)| BlockedStep {
            id,
            project: (slug, name),
            plan,
            text,
            note,
        })
        .collect();
    let attention = routines::attention(app, caller).await?;
    Ok(Waiting { suggestions, blocked, attention })
}

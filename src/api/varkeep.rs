use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;

use super::extract::Body;
use crate::{
    auth::Person,
    error::Result,
    projects,
    state::AppState,
    varkeep::{self, Entry, OpenTask, Task, TaskState, TaskText},
};

/// What is not done yet in any project.
pub async fn open(State(app): State<AppState>, person: Person) -> Result<Json<Vec<OpenTask>>> {
    Ok(Json(varkeep::open(&app, &person).await?))
}

pub async fn list(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<Vec<Task>>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(varkeep::list(&app, &person, &project).await?))
}

pub async fn add(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
    Body(TaskText { title, body, .. }): Body<TaskText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    varkeep::keep(&app, &person, &project, &[Entry { number: None, title, body }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path((slug, number)): Path<(String, i64)>,
    Body(input): Body<TaskText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    varkeep::change(&app, &person, &project, number, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(deny_unknown_fields)]
pub struct TaskChange {
    state: TaskState,
    note: Option<String>,
}

pub async fn set_state(
    State(app): State<AppState>,
    person: Person,
    Path((slug, number)): Path<(String, i64)>,
    Body(input): Body<TaskChange>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    varkeep::progress(&app, &person, &project, number, input.state, input.note.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path((slug, number)): Path<(String, i64)>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    varkeep::remove(&app, &person, &project, number).await?;
    Ok(StatusCode::NO_CONTENT)
}

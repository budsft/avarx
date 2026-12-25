use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;

use super::extract::Body;
use crate::{
    advice::{self, Advice, AdviceState},
    auth::Person,
    error::Result,
    projects,
    state::AppState,
};

pub async fn list(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<Vec<Advice>>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(advice::list(&app, &person, &project).await?))
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(deny_unknown_fields)]
pub struct AdviceChange {
    state: AdviceState,
    note: Option<String>,
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path((slug, number)): Path<(String, i64)>,
    Body(input): Body<AdviceChange>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    advice::change(&app, &person, &project, number, input.state, input.note.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path((slug, number)): Path<(String, i64)>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    advice::remove(&app, &person, &project, number).await?;
    Ok(StatusCode::NO_CONTENT)
}

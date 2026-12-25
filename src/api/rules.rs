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
    rules::{self, Rules},
    state::AppState,
};

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RulesText {
    body: String,
    /// `updatedAt` of the rules that were changed, or nothing if there were none.
    updated_at: Option<i64>,
}

pub async fn read(State(app): State<AppState>, person: Person) -> Result<Json<Rules>> {
    Ok(Json(rules::read(&app, &person, None).await?))
}

pub async fn save(
    State(app): State<AppState>,
    person: Person,
    Body(input): Body<RulesText>,
) -> Result<StatusCode> {
    rules::save(&app, &person, None, &input.body, input.updated_at).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn read_own(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<Rules>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(rules::read(&app, &person, Some(&project)).await?))
}

pub async fn save_own(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
    Body(input): Body<RulesText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    rules::save(&app, &person, Some(&project), &input.body, input.updated_at).await?;
    Ok(StatusCode::NO_CONTENT)
}

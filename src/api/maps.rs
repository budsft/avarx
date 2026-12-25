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
    map::{self, MapView},
    projects,
    state::AppState,
};

pub async fn view(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<MapView>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(map::view(&app, &project).await?))
}

#[derive(Deserialize)]
pub struct PlaceText {
    title: String,
    summary: String,
}

pub async fn edit_place(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
    Body(input): Body<PlaceText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    map::edit_place(&app, &person, &project, id, &input.title, &input.summary).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct RegionText {
    name: String,
    summary: String,
}

pub async fn edit_region(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
    Body(input): Body<RegionText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    map::edit_region(&app, &person, &project, id, &input.name, &input.summary).await?;
    Ok(StatusCode::NO_CONTENT)
}

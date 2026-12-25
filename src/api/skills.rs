use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use super::extract::Body;
use crate::{
    auth::Person,
    error::Result,
    skills::{self, SkillCard, SkillText},
    state::AppState,
};

pub async fn list(State(app): State<AppState>, person: Person) -> Result<Json<Vec<SkillCard>>> {
    Ok(Json(skills::list(&app, &person).await?))
}

pub async fn read(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
) -> Result<Json<SkillText>> {
    Ok(Json(skills::read(&app, &person, &name).await?))
}

/// Gives the name, which stands in the head of its text.
pub async fn add(
    State(app): State<AppState>,
    person: Person,
    Body(input): Body<SkillText>,
) -> Result<Json<String>> {
    Ok(Json(skills::save(&app, &person, None, &input).await?))
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
    Body(input): Body<SkillText>,
) -> Result<Json<String>> {
    Ok(Json(skills::save(&app, &person, Some(&name), &input).await?))
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
) -> Result<StatusCode> {
    skills::remove(&app, &person, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

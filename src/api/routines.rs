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
    routines::{self, Report, RoutineText},
    state::AppState,
};

pub async fn reports(State(app): State<AppState>, person: Person) -> Result<Json<Vec<Report>>> {
    Ok(Json(routines::reports(&app, &person).await?))
}

pub async fn report(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
) -> Result<Json<Report>> {
    Ok(Json(routines::report_of(&app, &person, &name).await?))
}

pub async fn read(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
) -> Result<Json<RoutineText>> {
    Ok(Json(routines::read(&app, &person, &name).await?))
}

/// Gives the address of the new routine.
pub async fn add(
    State(app): State<AppState>,
    person: Person,
    Body(input): Body<RoutineText>,
) -> Result<Json<String>> {
    Ok(Json(routines::save(&app, &person, None, &input).await?))
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
    Body(input): Body<RoutineText>,
) -> Result<StatusCode> {
    routines::save(&app, &person, Some(&name), &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path(name): Path<String>,
) -> Result<StatusCode> {
    routines::remove(&app, &person, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Settling {
    settled: bool,
}

pub async fn settle(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
    Body(input): Body<Settling>,
) -> Result<StatusCode> {
    routines::settle(&app, &person, id, input.settled).await?;
    Ok(StatusCode::NO_CONTENT)
}

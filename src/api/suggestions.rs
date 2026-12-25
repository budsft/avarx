use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use super::extract::Body;
use crate::{
    auth::Person,
    error::Result,
    state::AppState,
    suggestions::{self, Decision, Suggestion},
};

pub async fn open(State(app): State<AppState>, person: Person) -> Result<Json<Vec<Suggestion>>> {
    Ok(Json(suggestions::open(&app, &person).await?))
}

pub async fn accept(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
    Body(input): Body<Decision>,
) -> Result<StatusCode> {
    suggestions::accept(&app, &person, id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn decline(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    suggestions::decline(&app, &person, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

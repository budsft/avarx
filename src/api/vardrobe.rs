use axum::{
    Json,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use super::extract::Body;
use crate::{
    auth::Person,
    error::Result,
    state::AppState,
    vardrobe::{self, Piece, PieceCard, PieceText, Stage},
};

/// The web app puts the time of the last change into the address of a preview
/// or picture, so an address never means anything else.
const FOR_GOOD: &str = "private, max-age=31536000, immutable";

pub async fn list(State(app): State<AppState>, person: Person) -> Result<Json<Vec<PieceCard>>> {
    Ok(Json(vardrobe::list(&app, &person).await?))
}

pub async fn read(
    State(app): State<AppState>,
    person: Person,
    Path(number): Path<i64>,
) -> Result<Json<Piece>> {
    Ok(Json(vardrobe::read(&app, &person, number).await?))
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path(number): Path<i64>,
    Body(input): Body<PieceText>,
) -> Result<StatusCode> {
    vardrobe::change(&app, &person, number, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path(number): Path<i64>,
) -> Result<StatusCode> {
    vardrobe::remove(&app, &person, number).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct PreviewQuery {
    stage: Option<Stage>,
    #[serde(default)]
    fit: bool,
}

pub async fn preview(
    State(app): State<AppState>,
    person: Person,
    Path(number): Path<i64>,
    Query(query): Query<PreviewQuery>,
) -> Result<Response> {
    let piece = vardrobe::read(&app, &person, number).await?;
    let page = vardrobe::preview(&piece, query.stage.unwrap_or(piece.card.stage), query.fit);
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CONTENT_SECURITY_POLICY, vardrobe::PREVIEW_POLICY),
            (header::CACHE_CONTROL, FOR_GOOD),
        ],
        page,
    )
        .into_response())
}

pub async fn picture(
    State(app): State<AppState>,
    person: Person,
    Path(number): Path<i64>,
) -> Result<Response> {
    let (picture, kind) = vardrobe::picture(&app, &person, number).await?;
    Ok(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, FOR_GOOD.into())], picture)
        .into_response())
}

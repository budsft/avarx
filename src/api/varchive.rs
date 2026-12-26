use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

use super::extract::Body;
use crate::{
    auth::Person,
    error::Result,
    projects,
    state::AppState,
    varchive::{self, PageText, PageVersion, Varchive, VarchivePage},
};

pub async fn list(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<Varchive>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(varchive::list(&app, &person, &project).await?))
}

pub async fn read(
    State(app): State<AppState>,
    person: Person,
    Path((slug, page)): Path<(String, String)>,
) -> Result<Json<VarchivePage>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(varchive::read(&app, &person, &project, &page).await?))
}

/// Gives the address of the new page.
pub async fn add(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
    Body(input): Body<PageText>,
) -> Result<Json<String>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(varchive::add(&app, &person, &project, &input).await?))
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path((slug, page)): Path<(String, String)>,
    Body(input): Body<PageText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    varchive::change(&app, &person, &project, &page, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn versions(
    State(app): State<AppState>,
    person: Person,
    Path((slug, page)): Path<(String, String)>,
) -> Result<Json<Vec<PageVersion>>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(varchive::versions(&app, &person, &project, &page).await?))
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path((slug, page)): Path<(String, String)>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    varchive::remove(&app, &person, &project, &page).await?;
    Ok(StatusCode::NO_CONTENT)
}

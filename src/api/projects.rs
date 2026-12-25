use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;

use super::extract::Body;
use crate::{
    activity::{self, Activity},
    auth::Person,
    error::Result,
    projects::{self, Project, ProjectCard, ProjectChange, Whereabouts},
    state::AppState,
    waiting::{self, Waiting},
};

pub async fn list(State(app): State<AppState>, person: Person) -> Result<Json<Vec<ProjectCard>>> {
    Ok(Json(projects::cards(&app, &person).await?))
}

pub async fn find(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<Project>> {
    Ok(Json(projects::find(&app, &person, &slug).await?))
}

pub async fn add(
    State(app): State<AppState>,
    person: Person,
    Body(input): Body<ProjectChange>,
) -> Result<Json<Project>> {
    let whereabouts = Whereabouts { repo: Some(&input.repo_url), ..Whereabouts::default() };
    Ok(Json(projects::add(&app, &person, Some(&input.name), &input.summary, &whereabouts).await?))
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
    Body(input): Body<ProjectChange>,
) -> Result<Json<Project>> {
    Ok(Json(projects::change(&app, &person, &slug, &input).await?))
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<StatusCode> {
    projects::remove(&app, &person, &slug).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ActivityQuery {
    project: Option<String>,
}

pub async fn activity(
    State(app): State<AppState>,
    person: Person,
    Query(query): Query<ActivityQuery>,
) -> Result<Json<Vec<Activity>>> {
    Ok(Json(activity::recent(&app, &person, query.project.as_deref()).await?))
}

pub async fn waiting(State(app): State<AppState>, person: Person) -> Result<Json<Waiting>> {
    Ok(Json(waiting::read(&app, &person).await?))
}

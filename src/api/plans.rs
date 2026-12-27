use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use super::extract::Body;
use crate::{
    auth::Person,
    error::Result,
    plans::{self, Plan, PlanCard, PlanState, PlanText, StepChange, StepState},
    projects,
    state::AppState,
    varchive::{self, Mentions},
};

pub async fn list(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
) -> Result<Json<Vec<PlanCard>>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(plans::list(&app, &project).await?))
}

/// A plan, and what its text and the notes on it refer to.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct PlanView {
    #[serde(flatten)]
    plan: Plan,
    mentions: Mentions,
}

pub async fn read(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
) -> Result<Json<PlanView>> {
    let project = projects::find(&app, &person, &slug).await?;
    let plan = plans::read(&app, &project, id).await?;
    let on_steps = plan.steps.iter().map(|step| step.note.as_str());
    let notes = plan.notes.iter().map(|note| note.text.as_str());
    let texts: Vec<&str> = std::iter::once(plan.body.as_str()).chain(on_steps).chain(notes).collect();
    let mentions = varchive::mentions(&app, &person, &project, &texts.join("\n")).await?;
    Ok(Json(PlanView { plan, mentions }))
}

/// Gives the number of the new plan.
pub async fn add(
    State(app): State<AppState>,
    person: Person,
    Path(slug): Path<String>,
    Body(input): Body<PlanText>,
) -> Result<Json<i64>> {
    let project = projects::find(&app, &person, &slug).await?;
    Ok(Json(plans::save(&app, &person, &project, None, &input).await?))
}

pub async fn change(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
    Body(input): Body<PlanText>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    plans::save(&app, &person, &project, Some(id), &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    plans::remove(&app, &person, &project, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateChange {
    state: PlanState,
    /// `updatedAt` of the plan as the person sees it.
    updated_at: i64,
}

pub async fn set_state(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
    Body(input): Body<StateChange>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    plans::set_state(&app, &person, &project, id, input.state, input.updated_at).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a person ticks off or adds to the notes themselves.
#[derive(Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(deny_unknown_fields)]
pub struct Progress {
    #[serde(default)]
    step: Option<(i64, StepState)>,
    #[serde(default)]
    note: Option<String>,
}

pub async fn progress(
    State(app): State<AppState>,
    person: Person,
    Path((slug, id)): Path<(String, i64)>,
    Body(input): Body<Progress>,
) -> Result<StatusCode> {
    let project = projects::find(&app, &person, &slug).await?;
    let changes: Vec<_> =
        input.step.into_iter().map(|(step, state)| StepChange { step, state, note: None }).collect();
    plans::progress(&app, &person, &project, id, &changes, input.note.as_deref(), false).await?;
    Ok(StatusCode::NO_CONTENT)
}

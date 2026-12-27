use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde::{Deserialize, Serialize};

use super::{
    account,
    extract::{Address, Body},
};
use crate::{
    auth::{ClientKey, Person, Role},
    error::{Error, Result},
    people::{self, InvitationRequest, Invited, Offer, People},
    state::{App, AppState},
};

pub async fn list(State(app): State<AppState>, person: Person) -> Result<Json<People>> {
    Ok(Json(people::list(&app, &person).await?))
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(rename_all = "camelCase")]
pub struct CreatedInvitation {
    id: i64,
    /// Shown once; only the hash of its secret is stored.
    link: String,
    expires_at: i64,
}

pub async fn invite(
    State(app): State<AppState>,
    person: Person,
    Address(address): Address,
    Body(input): Body<InvitationRequest>,
) -> Result<Json<CreatedInvitation>> {
    let Invited { id, expires_at, secret } = people::invite(&app, &person, &input).await?;
    // What stands behind a `#` is never sent, so it is in nobody's log.
    Ok(Json(CreatedInvitation { id, link: format!("{address}/join#{secret}"), expires_at }))
}

pub async fn take_back(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    people::take_back(&app, &person, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct NewRole {
    role: Role,
}

pub async fn change_role(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
    Body(input): Body<NewRole>,
) -> Result<StatusCode> {
    people::change_role(&app, &person, id, input.role).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    people::remove(&app, &person, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Secret {
    secret: String,
}

/// Needs no session. The secret comes in the body, because addresses are logged.
pub async fn offer(
    State(app): State<AppState>,
    client: ClientKey,
    Body(input): Body<Secret>,
) -> Result<Json<Offer>> {
    app.throttle.check(&client)?;
    let offer = people::offer(&app, &input.secret).await;
    count_guess(&app, client, &offer);
    Ok(Json(offer?))
}

#[derive(Deserialize)]
pub struct Accept {
    secret: String,
    username: String,
    password: String,
}

/// Needs no session, and starts one.
pub async fn accept(
    State(app): State<AppState>,
    client: ClientKey,
    headers: HeaderMap,
    Body(input): Body<Accept>,
) -> Result<Response> {
    app.throttle.check(&client)?;
    let accepted = people::accept(&app, &input.secret, &input.username, &input.password).await;
    count_guess(&app, client, &accepted);
    account::signed_in(&app, accepted?.user_id, &headers).await
}

/// A link that does not exist may be a guess, and so may the password of a name
/// that is taken.
fn count_guess<T>(app: &App, client: ClientKey, result: &Result<T>) {
    if let Err(
        Error::NotFound { code: "no_invitation", .. } | Error::Conflict { code: "name_taken", .. },
    ) = result
    {
        app.throttle.failed(client);
    }
}

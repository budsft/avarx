use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::extract::{Address, Body};
use crate::{
    auth::{ClientKey, Device, Person, Role, Token, TokenRequest, clear_cookie},
    error::{Error, Result},
    look::{self, Look},
    state::AppState,
};

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum AccountState {
    /// No account exists yet.
    Setup,
    SignedOut,
    SignedIn {
        username: String,
        role: Role,
        workspace: String,
    },
}

/// What the web app needs before it can draw its first screen.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct Bootstrap {
    pub version: &'static str,
    pub account: AccountState,
    pub look: Look,
    /// The number of the last event before all this was read.
    pub events: Option<i64>,
}

pub async fn bootstrap(app: &AppState, person: Option<&Person>) -> Result<Bootstrap> {
    let version = env!("CARGO_PKG_VERSION");
    let Some(person) = person else {
        let account = if app.accounts.needs_setup().await? {
            AccountState::Setup
        } else {
            AccountState::SignedOut
        };
        return Ok(Bootstrap { version, account, look: Look::default(), events: None });
    };
    let events = Some(app.events.last());
    let workspace: String = sqlx::query_scalar("SELECT name FROM workspaces WHERE id = ?1")
        .bind(person.workspace_id)
        .fetch_one(&app.db.read)
        .await?;
    let account =
        AccountState::SignedIn { username: person.username.clone(), role: person.role, workspace };
    Ok(Bootstrap { version, account, look: look::load(app, person.user_id).await?, events })
}

pub async fn get_bootstrap(State(app): State<AppState>, headers: HeaderMap) -> Result<Json<Bootstrap>> {
    let person = app.sessions.authenticate(&headers).await?;
    Ok(Json(bootstrap(&app, person.as_ref()).await?))
}

#[derive(Deserialize)]
pub struct SetUp {
    code: String,
    username: String,
    password: String,
}

pub async fn set_up(
    State(app): State<AppState>,
    client: ClientKey,
    headers: HeaderMap,
    Body(input): Body<SetUp>,
) -> Result<Response> {
    app.throttle.check(&client)?;
    let created = app.accounts.set_up(&input.code, &input.username, &input.password).await;
    if let Err(Error::Forbidden(_)) = created {
        app.throttle.failed(client);
    }
    let user_id = created?;
    tracing::info!("the first account was created");
    signed_in(&app, user_id, &headers).await
}

#[derive(Deserialize)]
pub struct LogIn {
    username: String,
    password: String,
}

pub async fn log_in(
    State(app): State<AppState>,
    client: ClientKey,
    headers: HeaderMap,
    Body(input): Body<LogIn>,
) -> Result<Response> {
    app.throttle.check(&client)?;
    match app.accounts.verify(&input.username, &input.password).await? {
        Some(user_id) => {
            app.throttle.succeeded(&client);
            signed_in(&app, user_id, &headers).await
        }
        None => {
            app.throttle.failed(client);
            Err(Error::bad_request("wrong_credentials", "that name and password do not match"))
        }
    }
}

pub async fn signed_in(app: &AppState, user_id: i64, headers: &HeaderMap) -> Result<Response> {
    let cookie = app.sessions.start(user_id, headers).await?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

pub async fn log_out(
    State(app): State<AppState>,
    headers: HeaderMap,
    person: Person,
) -> Result<Response> {
    app.sessions.end(&person, person.session_id).await?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear_cookie(&headers))]).into_response())
}

pub async fn get_look(State(app): State<AppState>, person: Person) -> Result<Json<Look>> {
    Ok(Json(look::load(&app, person.user_id).await?))
}

pub async fn save_look(
    State(app): State<AppState>,
    person: Person,
    Body(look): Body<Look>,
) -> Result<StatusCode> {
    look::save(&app, &person, look).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ChangePassword {
    current: String,
    new: String,
}

/// Also signs out every other device, in case one of them is the reason.
pub async fn change_password(
    State(app): State<AppState>,
    person: Person,
    client: ClientKey,
    Body(input): Body<ChangePassword>,
) -> Result<StatusCode> {
    app.throttle.check(&client)?;
    let changed = app.accounts.change_password(person.user_id, &input.current, &input.new).await;
    if let Err(Error::BadRequest { code: "wrong_password", .. }) = changed {
        app.throttle.failed(client);
    }
    changed?;
    app.sessions.end_others(&person).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn devices(State(app): State<AppState>, person: Person) -> Result<Json<Vec<Device>>> {
    Ok(Json(app.sessions.list(&person).await?))
}

pub async fn end_device(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    app.sessions.end(&person, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn end_other_devices(State(app): State<AppState>, person: Person) -> Result<StatusCode> {
    app.sessions.end_others(&person).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn tokens(State(app): State<AppState>, person: Person) -> Result<Json<Vec<Token>>> {
    Ok(Json(app.tokens.list(&person).await?))
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CreatedToken {
    token: Token,
    /// Shown once; only its hash is stored.
    secret: String,
    /// The address to use it with.
    address: String,
}

pub async fn create_token(
    State(app): State<AppState>,
    person: Person,
    Address(address): Address,
    Body(input): Body<TokenRequest>,
) -> Result<Json<CreatedToken>> {
    let (token, secret) = app.tokens.create(&person, &input).await?;
    Ok(Json(CreatedToken { token, secret, address }))
}

pub async fn revoke_token(
    State(app): State<AppState>,
    person: Person,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    app.tokens.revoke(&person, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

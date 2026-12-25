use axum::{
    extract::{FromRequest, FromRequestParts, Request, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header, request::Parts},
};
use serde::de::DeserializeOwned;

use crate::{
    auth::{Agent, Person, is_https},
    error::Error,
    events::Topic,
    state::{App, AppState},
};

/// Whoever is signed in, by the cookie of their session.
impl FromRequestParts<AppState> for Person {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Self, Error> {
        app.sessions.authenticate(&parts.headers).await?.ok_or(Error::Unauthorized)
    }
}

/// An AI, by its token.
impl FromRequestParts<AppState> for Agent {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Self, Error> {
        let (agent, first) =
            app.tokens.authenticate(&parts.headers).await?.ok_or(Error::Unauthorized)?;
        if first {
            // The page that shows how to connect is waiting for this.
            app.events.send(&agent, Topic::Tokens, None);
        }
        Ok(agent)
    }
}

/// A JSON body whose errors use the API's error format.
pub struct Body<T>(pub T);

impl<S, T> FromRequest<S> for Body<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Error;

    async fn from_request(request: Request, state: &S) -> Result<Self, Error> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(json_error(&rejection)),
        }
    }
}

fn json_error(rejection: &JsonRejection) -> Error {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        Error::PayloadTooLarge
    } else {
        Error::bad_request("invalid_json", rejection.body_text())
    }
}

/// The address this Avarx is reached at, without a slash at the end. It goes
/// into links and commands that are handed to people and AIs.
pub struct Address(pub String);

impl Address {
    pub fn of(app: &App, headers: &HeaderMap) -> Self {
        if let Some(url) = &app.config.url {
            return Self(url.clone());
        }
        let host = headers
            .get(header::HOST)
            .and_then(|value| value.to_str().ok())
            .filter(|host| {
                host.chars().all(|letter| letter.is_ascii_alphanumeric() || ".:-[]".contains(letter))
            })
            .map_or_else(|| app.config.bind.to_string(), ToOwned::to_owned);
        let scheme = if is_https(headers) { "https" } else { "http" };
        Self(format!("{scheme}://{host}"))
    }
}

impl FromRequestParts<AppState> for Address {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Self, Self::Rejection> {
        Ok(Self::of(app, &parts.headers))
    }
}

//! HTTP surface. `/api/*` serves the web app and needs a session cookie.
//! `/mcp` and `/api/v1/*` serve AIs and need a token.

pub mod account;
mod advice;
mod events;
pub(crate) mod extract;
mod guard;
mod maps;
mod plans;
mod projects;
mod routines;
mod rules;
mod scan;
mod skills;
mod suggestions;
mod v1;
mod vardrobe;
mod wiki;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    middleware,
    routing::{delete, get, post, put},
};
use serde::Serialize;
use tower_http::{catch_panic::CatchPanicLayer, compression::CompressionLayer};

use crate::{
    error::{Error, Result},
    mcp,
    state::AppState,
    web,
};

const MAX_BODY: usize = 2 * 1024 * 1024;

pub fn router(app: AppState) -> Router {
    let ui = Router::new()
        .route("/bootstrap", get(account::get_bootstrap))
        .route("/setup", post(account::set_up))
        .route("/login", post(account::log_in))
        .route("/logout", post(account::log_out))
        .route("/account/look", get(account::get_look).put(account::save_look))
        .route("/account/password", post(account::change_password))
        .route("/account/devices", get(account::devices).delete(account::end_other_devices))
        .route("/account/devices/{id}", delete(account::end_device))
        .route("/account/tokens", get(account::tokens).post(account::create_token))
        .route("/account/tokens/{id}", delete(account::revoke_token))
        .route("/activity", get(projects::activity))
        .route("/waiting", get(projects::waiting))
        .route("/projects", get(projects::list).post(projects::add))
        .route("/projects/{project}", get(projects::find).put(projects::change).delete(projects::remove))
        .route("/projects/{project}/map", get(maps::view))
        .route("/projects/{project}/map/places/{id}", put(maps::edit_place))
        .route("/projects/{project}/map/regions/{id}", put(maps::edit_region))
        .route("/projects/{project}/advice", get(advice::list))
        .route("/projects/{project}/advice/{number}", put(advice::change).delete(advice::remove))
        .route("/projects/{project}/wiki", get(wiki::list).post(wiki::add))
        .route("/projects/{project}/wiki/{page}", get(wiki::read).put(wiki::change).delete(wiki::remove))
        .route("/projects/{project}/wiki/{page}/versions", get(wiki::versions))
        .route("/projects/{project}/plans", get(plans::list).post(plans::add))
        .route(
            "/projects/{project}/plans/{plan}",
            get(plans::read).put(plans::change).delete(plans::remove),
        )
        .route("/projects/{project}/plans/{plan}/state", put(plans::set_state))
        .route("/projects/{project}/plans/{plan}/progress", post(plans::progress))
        .route("/projects/{project}/rules", get(rules::read_own).put(rules::save_own))
        .route("/rules", get(rules::read).put(rules::save))
        .route("/skills", get(skills::list).post(skills::add))
        .route("/skills/{name}", get(skills::read).put(skills::change).delete(skills::remove))
        .route("/suggestions", get(suggestions::open))
        .route("/suggestions/{id}/accept", post(suggestions::accept))
        .route("/suggestions/{id}/decline", post(suggestions::decline))
        .route("/reports", get(routines::reports))
        .route("/reports/{routine}", get(routines::report))
        .route("/results/{id}/settle", post(routines::settle))
        .route("/routines", post(routines::add))
        .route("/routines/{routine}", get(routines::read).put(routines::change).delete(routines::remove))
        .route("/vardrobe", get(vardrobe::list))
        .route("/vardrobe/{number}", get(vardrobe::read).put(vardrobe::change).delete(vardrobe::remove))
        .route("/vardrobe/{number}/preview", get(vardrobe::preview))
        .route("/vardrobe/{number}/picture", get(vardrobe::picture))
        .route("/events", get(events::follow))
        .fallback(unknown_route)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn(guard::same_origin))
        .layer(middleware::from_fn(guard::no_store));

    Router::new()
        .nest("/api/v1", v1::router())
        .nest("/api", ui)
        .merge(mcp::router(app.clone()))
        .route("/scan/{secret}", post(scan::take).layer(DefaultBodyLimit::max(scan::MAX_BODY)))
        .route("/llms.txt", get(v1::llms))
        .route("/healthz", get(health))
        .fallback(get(web::serve))
        .with_state(app)
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::security_headers))
        .layer(middleware::from_fn(guard::log_request))
        .layer(CatchPanicLayer::custom(guard::panicked))
}

pub(crate) async fn unknown_route() -> Error {
    Error::not_found("unknown_route", "there is nothing at this address")
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn health(State(app): State<AppState>) -> Result<Json<Health>> {
    app.db.ping().await?;
    Ok(Json(Health { status: "ok" }))
}

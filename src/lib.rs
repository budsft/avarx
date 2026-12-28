pub mod activity;
pub mod advice;
pub mod api;
pub mod auth;
pub mod clock;
pub mod compare;
pub mod config;
pub mod db;
pub mod error;
pub mod events;
pub mod look;
pub mod map;
mod mcp;
pub mod people;
pub mod plans;
pub mod projects;
pub mod routines;
pub mod rules;
pub mod scan;
pub mod skills;
pub mod state;
pub mod suggestions;
pub mod text;
pub mod tools;
pub mod varchive;
pub mod vardrobe;
pub mod waiting;
mod web;
mod words;

use std::net::SocketAddr;

use config::Config;
use error::{Error, Result};
use state::App;

/// Runs the server until it is asked to stop.
pub async fn serve(config: Config) -> Result<()> {
    let address = config.bind;
    // Whoever starts it in another folder finds an empty Avarx there, and has to see why.
    let data = std::path::absolute(&config.data_dir).unwrap_or_else(|_| config.data_dir.clone());
    let app = App::new(config).await?;
    if app.accounts.needs_setup().await?
        && let Some(code) = app.accounts.setup_code()
    {
        tracing::info!("no account exists yet; open Avarx and enter this setup code: {code}");
    }
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| Error::internal("could not listen on the configured address", error))?;
    // Port 0 lets the system choose one, so the log has to name it.
    let address = listener.local_addr().unwrap_or(address);
    tracing::info!(version = env!("CARGO_PKG_VERSION"), %address, data = %data.display(), "Avarx is running");

    let shutdown = app.shutdown.clone();
    let service = api::router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(async move {
            stop_signal().await;
            tracing::info!("shutting down");
            shutdown.cancel();
        })
        .await
        .map_err(|error| Error::internal("the server stopped unexpectedly", error))?;
    app.db.close().await;
    Ok(())
}

async fn stop_signal() {
    let interrupt = async { tokio::signal::ctrl_c().await.expect("Ctrl-C handler") };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { () = interrupt => {}, () = terminate => {} }
}

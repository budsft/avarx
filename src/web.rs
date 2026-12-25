//! Serves the built web app from inside the binary.

use std::path::{Component, Path};

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::{EmbeddedFile, RustEmbed, utils::read_file_from_fs};

use crate::{
    api::account::bootstrap,
    error::Result,
    state::{App, AppState},
};

#[derive(RustEmbed)]
#[folder = "web/dist"]
#[allow_missing = true]
struct Assets;

const MISSING: &str = "The web app is not built. Run `bun run build` in web/, or use its dev server.";

fn asset(app: &App, path: &str) -> Option<EmbeddedFile> {
    let Some(folder) = &app.config.web_dir else { return Assets::get(path) };
    // Nothing in an address may lead out of the folder.
    let is_inside = Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
    if is_inside { read_file_from_fs(&folder.join(path)).ok() } else { None }
}

/// Files by path; every other path is a page of the app.
pub async fn serve(State(app): State<AppState>, headers: HeaderMap, uri: Uri) -> Result<Response> {
    let path = uri.path().trim_start_matches('/');
    if path != "index.html"
        && let Some(file) = asset(&app, path)
    {
        let etag = format!("\"{}\"", hex::encode(&file.metadata.sha256_hash()[..16]));
        // Vite puts a content hash in these names, so they never change.
        let cache =
            if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
        if headers.get(header::IF_NONE_MATCH).is_some_and(|value| value.as_bytes() == etag.as_bytes()) {
            return Ok((StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response());
        }
        let content_type = file.metadata.mimetype().to_owned();
        return Ok((
            [
                (header::CONTENT_TYPE, content_type),
                (header::CACHE_CONTROL, cache.to_owned()),
                (header::ETAG, etag),
            ],
            file.data.into_owned(),
        )
            .into_response());
    }
    // An AI that looks for a way to sign in must not take a page for an answer.
    if path.starts_with("assets/") || path.starts_with(".well-known/") {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let Some(page) = asset(&app, "index.html") else {
        return Ok((StatusCode::NOT_FOUND, MISSING).into_response());
    };
    let page = String::from_utf8_lossy(&page.data);
    page_with_bootstrap(&app, &headers, &page).await
}

/// Puts the session into the page, so the first paint already has the right
/// theme and no extra request is needed.
async fn page_with_bootstrap(app: &AppState, headers: &HeaderMap, page: &str) -> Result<Response> {
    let person = app.sessions.authenticate(headers).await?;
    let bootstrap = bootstrap(app, person.as_ref()).await?;
    let look = bootstrap.look;
    // `<` could end the script element early.
    let data = serde_json::to_string(&bootstrap)?.replace('<', "\\u003c");
    let page = page
        .replacen(
            "data-theme=\"default\" data-mode=\"system\"",
            &format!("data-theme=\"{}\" data-mode=\"{}\"", look.theme, look.mode),
            1,
        )
        .replacen(
            "</head>",
            &format!("<script id=\"bootstrap\" type=\"application/json\">{data}</script></head>"),
            1,
        );
    let mut response = page.into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

//! Middleware for every request: origin checks, headers, logging and panics.

use std::{any::Any, time::Instant};

use axum::{
    extract::{MatchedPath, Request},
    http::{HeaderMap, HeaderName, HeaderValue, Method, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use tracing::Instrument;
use url::Url;

use crate::error::{Error, ErrorCode};

/// Cookies are sent on cross-site requests in some cases, so requests that
/// change something must come from this site.
pub async fn same_origin(request: Request, next: Next) -> Response {
    let safe = matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if safe || is_same_origin(request.headers()) {
        next.run(request).await
    } else {
        Error::Forbidden("this request came from another site").into_response()
    }
}

fn is_same_origin(headers: &HeaderMap) -> bool {
    let text = |name: HeaderName| headers.get(name).and_then(|value| value.to_str().ok());
    if let Some(site) = text(HeaderName::from_static("sec-fetch-site")) {
        return matches!(site, "same-origin" | "none");
    }
    match text(header::ORIGIN) {
        Some(origin) => {
            let origin = Url::parse(origin).ok();
            let origin_host = origin.as_ref().and_then(|url| {
                let host = url.host_str()?;
                Some(url.port().map_or(host.to_owned(), |port| format!("{host}:{port}")))
            });
            origin_host.is_some() && origin_host.as_deref() == text(header::HOST)
        }
        // Not a browser, so there is no ambient cookie to abuse.
        None => true,
    }
}

pub async fn no_store(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response.headers_mut().entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    response
}

/// Everything comes from here. Previews of the Vardrobe run code from other
/// projects, so they answer with a policy of their own that shuts them in.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; \
    img-src 'self' data: blob:; \
    style-src 'self' 'unsafe-inline'; \
    worker-src 'self' blob:; \
    frame-src 'self'; \
    object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-security-policy", CONTENT_SECURITY_POLICY),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "same-origin"),
        ("cross-origin-opener-policy", "same-origin"),
        ("permissions-policy", "camera=(), geolocation=(), microphone=()"),
    ] {
        headers.entry(HeaderName::from_static(name)).or_insert(HeaderValue::from_static(value));
    }
    response
}

/// One line per request. Query strings, bodies and headers are left out: they
/// can hold private pages and secrets.
pub async fn log_request(request: Request, next: Next) -> Response {
    let route =
        request.extensions().get::<MatchedPath>().map_or("<page>", MatchedPath::as_str).to_owned();
    let quiet = matches!(route.as_str(), "/healthz" | "<page>");
    let span = tracing::error_span!("request", method = %request.method(), route);
    async move {
        let started = Instant::now();
        let response = next.run(request).await;
        let status = response.status();
        let ms = started.elapsed().as_millis();
        let code = response.extensions().get::<ErrorCode>().map(|code| code.0);
        if status.is_server_error() {
            tracing::error!(status = status.as_u16(), ms, code, "request failed");
        } else if status.is_client_error() {
            tracing::warn!(status = status.as_u16(), ms, code, "request refused");
        } else if quiet {
            tracing::debug!(status = status.as_u16(), ms, "request served");
        } else {
            tracing::info!(status = status.as_u16(), ms, "request served");
        }
        response
    }
    .instrument(span)
    .await
}

pub fn panicked(cause: Box<dyn Any + Send + 'static>) -> Response {
    let message = cause
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| cause.downcast_ref::<&str>().copied())
        .unwrap_or("unknown");
    Error::internal("a request handler panicked", message).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| (HeaderName::from_static(name), HeaderValue::from_static(value)))
            .collect()
    }

    #[test]
    fn only_requests_from_this_site_may_change_things() {
        for (pairs, allowed) in [
            (vec![("sec-fetch-site", "same-origin")], true),
            (vec![("sec-fetch-site", "none")], true),
            (vec![("sec-fetch-site", "same-site")], false),
            (vec![("sec-fetch-site", "cross-site")], false),
            (vec![("origin", "https://avarx.example"), ("host", "avarx.example")], true),
            (vec![("origin", "http://10.0.0.2:8900"), ("host", "10.0.0.2:8900")], true),
            (vec![("origin", "https://evil.example"), ("host", "avarx.example")], false),
            (vec![("origin", "null"), ("host", "avarx.example")], false),
            (vec![("host", "avarx.example")], true),
        ] {
            assert_eq!(is_same_origin(&headers(&pairs)), allowed, "{pairs:?}");
        }
    }
}

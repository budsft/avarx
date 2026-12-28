//! A browser and an AI that talk to the real router.

use std::sync::Arc;

use avarx::{
    api,
    auth::Role,
    config::Config,
    state::{App, AppState},
};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tower::ServiceExt;

pub const SETUP_CODE: &str = "TEST-CODE";
pub const PASSWORD: &str = "correct horse";

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub bytes: Vec<u8>,
    pub json: Value,
}

impl Reply {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// The reply, after making sure that it is a good one.
    pub fn ok(self) -> Self {
        assert!(self.status.is_success(), "{}: {}", self.status, self.text());
        self
    }
}

pub async fn send(router: &Router, request: Request<Body>) -> Reply {
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes().to_vec();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply { status, headers, bytes, json }
}

/// A browser with its cookie.
#[derive(Clone)]
pub struct Client {
    pub app: AppState,
    pub router: Router,
    cookie: Option<String>,
    _dir: Arc<tempfile::TempDir>,
}

impl Client {
    pub async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            data_dir: dir.path().to_owned(),
            setup_code: Some(SETUP_CODE.into()),
            ..Config::default()
        };
        let app = App::new(config).await.unwrap();
        Self { router: api::router(app.clone()), app, cookie: None, _dir: Arc::new(dir) }
    }

    pub async fn signed_in() -> Self {
        let mut client = Self::start().await;
        client.sign_up().await;
        client
    }

    pub async fn sign_up(&mut self) {
        let input = json!({ "code": SETUP_CODE, "username": "vera", "password": PASSWORD });
        self.post("/api/setup", input).await.ok();
    }

    /// The same person or another one, on another device.
    pub async fn sign_in(&self, username: &str) -> Self {
        let mut other = self.stranger();
        other.post("/api/login", json!({ "username": username, "password": PASSWORD })).await.ok();
        other
    }

    /// Somebody else in the same workspace.
    pub async fn with_person(&self, username: &str, role: Role) -> Self {
        self.app.accounts.add_person(username, PASSWORD, role).await.unwrap();
        self.sign_in(username).await
    }

    /// Somebody who has no account yet, at a browser of their own.
    pub fn stranger(&self) -> Self {
        Self { cookie: None, ..self.clone() }
    }

    /// Follows the changes as an open page does, all the time. The task ends when
    /// the server closes the connection.
    pub async fn listen(&self) -> JoinHandle<()> {
        let cookie = self.cookie.as_deref().unwrap();
        let request = Request::builder().uri("/api/events").header(header::COOKIE, cookie);
        let response = self.router.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut stream = response.into_body();
        let first = stream.frame().await.unwrap().unwrap().into_data().unwrap();
        assert!(String::from_utf8_lossy(&first).contains("connected"));
        tokio::spawn(async move { while stream.frame().await.is_some() {} })
    }

    pub async fn send(&mut self, method: Method, path: &str, body: Option<Value>) -> Reply {
        let mut request = Request::builder().method(method).uri(path).header(header::HOST, "avarx.test");
        if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let body = match body {
            Some(value) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let reply = send(&self.router, request.body(body).unwrap()).await;
        if let Some(cookie) = reply.headers.get(header::SET_COOKIE) {
            let pair = cookie.to_str().unwrap().split(';').next().unwrap();
            self.cookie = (!pair.ends_with('=')).then(|| pair.to_owned());
        }
        reply
    }

    pub async fn get(&mut self, path: &str) -> Reply {
        self.send(Method::GET, path, None).await
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Reply {
        self.send(Method::POST, path, Some(body)).await
    }

    pub async fn put(&mut self, path: &str, body: Value) -> Reply {
        self.send(Method::PUT, path, Some(body)).await
    }

    pub async fn delete(&mut self, path: &str) -> Reply {
        self.send(Method::DELETE, path, None).await
    }

    /// An AI that acts for this person.
    pub async fn agent(&mut self) -> Agent {
        self.agent_with(json!({ "name": "Claude", "access": "write", "sensitive": false })).await
    }

    pub async fn agent_with(&mut self, token: Value) -> Agent {
        let created = self.post("/api/account/tokens", token).await.ok().json;
        Agent { router: self.router.clone(), secret: created["secret"].as_str().unwrap().into() }
    }
}

/// An AI with its token.
#[derive(Clone)]
pub struct Agent {
    pub router: Router,
    pub secret: String,
}

impl Agent {
    pub async fn request(&self, method: Method, path: &str, body: Option<Value>) -> Reply {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "avarx.test")
            .header(header::AUTHORIZATION, format!("Bearer {}", self.secret));
        let body = body.map_or_else(Body::empty, |value| Body::from(value.to_string()));
        send(&self.router, request.body(body).unwrap()).await
    }

    /// Calls a tool and gives its answer, or why it was refused.
    pub async fn try_call(&self, tool: &str, arguments: Value) -> Result<String, String> {
        let reply = self.request(Method::POST, &format!("/api/v1/tools/{tool}"), Some(arguments)).await;
        if reply.status.is_success() {
            Ok(reply.text())
        } else {
            Err(reply.json["error"]["message"].as_str().unwrap_or("no message").to_owned())
        }
    }

    pub async fn call(&self, tool: &str, arguments: Value) -> String {
        self.try_call(tool, arguments).await.unwrap_or_else(|error| panic!("{tool}: {error}"))
    }

    /// One MCP request, in the way of the current protocol.
    pub async fn mcp(&self, method: &str, params: Value) -> Reply {
        let mut params = params;
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": { "name": "test-agent", "title": "Test Agent", "version": "1.0" },
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header(header::HOST, "avarx.test")
            .header(header::AUTHORIZATION, format!("Bearer {}", self.secret))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("mcp-protocol-version", "2026-07-28")
            .header("mcp-method", method);
        if let Some(name) = params.get("name").or(params.get("uri")).and_then(Value::as_str) {
            request = request.header("mcp-name", name);
        }
        send(&self.router, request.body(Body::from(body.to_string())).unwrap()).await
    }
}

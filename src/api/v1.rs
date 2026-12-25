//! The door for AIs and scripts that do not speak MCP. It offers the same
//! tools, by name.

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Serialize;
use serde_json::{Map, Value};

use super::{extract::Address, unknown_route};
use crate::{
    auth::Agent,
    error::{Error, Result},
    state::AppState,
    tools::{self, Context},
};

const MAX_BODY: usize = 12 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/tools", get(list))
        .route("/tools/{name}", post(call))
        .fallback(unknown_route)
        .layer(DefaultBodyLimit::max(MAX_BODY))
}

#[derive(Serialize)]
struct ToolView {
    name: &'static str,
    description: &'static str,
    arguments: &'static Map<String, Value>,
}

async fn list(_agent: Agent) -> Json<Vec<ToolView>> {
    let view = |tool: &'static tools::Tool| ToolView {
        name: tool.name,
        description: tool.description,
        arguments: &tool.schema,
    };
    Json(tools::ALL.iter().map(view).collect())
}

/// Calls a tool with a JSON object as its arguments, and answers in plain text.
async fn call(
    State(app): State<AppState>,
    agent: Agent,
    Address(address): Address,
    Path(name): Path<String>,
    body: Bytes,
) -> Result<String> {
    let arguments = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).map_err(|error| {
            Error::bad_request("invalid_json", format!("send a JSON object: {error}"))
        })?
    };
    tools::call(&Context { app: &app, caller: &agent, address: &address }, &name, arguments).await
}

/// How to use this Avarx, for an AI that only has its address and a token.
pub async fn llms(Address(address): Address) -> Response {
    use std::fmt::Write;

    let mut text = format!(
        "# Avarx\n\n{}\n\n## How to use it\n\nIf you speak MCP, connect to {address}/mcp. Otherwise every \
         tool is an address:\n\n```\ncurl -s {address}/api/v1/tools/start \\\n  -H \"Authorization: Bearer \
         $AVARX_TOKEN\" \\\n  -d '{{\"folder\": \"/path/to/project\"}}'\n```\n\nSend a JSON object. The \
         answer is plain text. A person creates the token at {address}/settings/connect. `GET \
         {address}/api/v1/tools` lists the arguments of each tool as JSON Schema.\n\n## Tools\n\n",
        crate::mcp::INSTRUCTIONS.trim(),
    );
    for tool in tools::ALL.iter() {
        let _ = writeln!(text, "- `{}`: {}", tool.name, tool.description);
    }
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response()
}

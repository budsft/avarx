//! The door for AIs and scripts that do not speak MCP. It offers the same
//! tools, by name.

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::extract::Address;
use crate::{
    auth::Agent,
    error::{Error, Result, unknown_route},
    projects, rules,
    state::AppState,
    tools::{self, Context},
};

const MAX_BODY: usize = 12 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/tools", get(list))
        .route("/tools/{name}", post(call))
        .route("/rules", get(told_rules))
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

#[derive(Deserialize)]
struct Whereabouts {
    folder: Option<String>,
    repo: Option<String>,
}

/// Programs keep no more than this from what a hook prints.
const MAX_HOOK: usize = 9_800;

/// The rules as plain text, for a hook that puts them into every new session.
async fn told_rules(
    State(app): State<AppState>,
    agent: Agent,
    Query(query): Query<Whereabouts>,
) -> Result<String> {
    let whereabouts = projects::Whereabouts {
        project: None,
        repo: query.repo.as_deref(),
        folder: query.folder.as_deref(),
    };
    let project = projects::recognise(&app, &agent, &whereabouts).await?;
    let mut text = rules::told(&app, &agent, project.as_ref()).await?;
    let more = match &project {
        Some(project) => format!(
            "\n\nAvarx knows this project as `{}`. Call its tool `start` with that as `project` when you \
             need its map, Varchive or plans. ",
            project.slug
        ),
        None if text.is_empty() => return Ok(text),
        None => String::new(),
    };
    if text.len() + more.len() + 200 > MAX_HOOK {
        let mut end = MAX_HOOK - more.len() - 200;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(text[..end].rfind('\n').unwrap_or(end));
        text.push_str(
            "\n\nThese rules are longer than what fits here. Call `start` of Avarx for all of them.",
        );
        text.push_str(&more);
    } else if project.is_some() {
        text.push_str(&more);
        text.push_str("You have its rules now, so pass `knows_rules: true`.");
    }
    Ok(text)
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

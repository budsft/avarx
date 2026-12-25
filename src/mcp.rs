//! The door for AIs that speak MCP, at `/mcp`. It has no logic of its own: a
//! request is authenticated, and then a tool is called or a skill handed out.

use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
        ToolAnnotations,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde_json::Value;

use crate::{
    api::extract::Address,
    auth::Agent,
    error::Error,
    events::Topic,
    state::AppState,
    tools::{self, Context},
};

/// The Vardrobe takes pictures, which arrive as text.
const MAX_BODY: usize = 12 * 1024 * 1024;

/// Programs may cut this off after 2,000 characters, so it stays below.
pub const INSTRUCTIONS: &str = include_str!("../skills/instructions.md");

pub fn router(app: AppState) -> Router<AppState> {
    let config = StreamableHttpServerConfig::default()
        // Nothing is remembered between requests, so a restart goes unnoticed.
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(MAX_BODY)
        // This check protects servers that trust whoever reaches them. Here
        // every request needs a token, which another website does not have.
        .disable_allowed_hosts()
        .with_cancellation_token(app.shutdown.child_token());
    let handler = Handler { app: app.clone() };
    let service = StreamableHttpService::new(
        move || Ok(handler.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    Router::new().route_service("/mcp", service).layer(middleware::from_fn_with_state(app, authenticate))
}

/// Who is asking, attached to the request for the handler below.
#[derive(Clone)]
struct Asking {
    agent: Agent,
    address: String,
}

async fn authenticate(
    State(app): State<AppState>,
    Address(address): Address,
    agent: Result<Agent, Error>,
    mut request: Request,
    next: Next,
) -> Response {
    match agent {
        Ok(agent) => {
            request.extensions_mut().insert(Asking { agent, address });
            next.run(request).await
        }
        Err(error) => {
            let _ = app;
            let mut response = error.into_response();
            response.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            response
        }
    }
}

#[derive(Clone)]
struct Handler {
    app: AppState,
}

impl Handler {
    /// Who is asking. Also remembers which program that is.
    async fn asking(&self, context: &RequestContext<RoleServer>) -> Result<Asking, ErrorData> {
        let asking = context
            .extensions
            .get::<Parts>()
            .and_then(|parts| parts.extensions.get::<Asking>())
            .cloned()
            .ok_or_else(|| ErrorData::internal_error("the request has no caller", None))?;
        if let Some(client) = context.client_info() {
            let name = client.title.unwrap_or(client.name);
            let news =
                self.app.tokens.introduce(&asking.agent, &format!("{name} {}", client.version)).await;
            if matches!(news, Ok(true)) {
                self.app.events.send(&asking.agent, Topic::Tokens, None);
            }
        }
        Ok(asking)
    }
}

impl ServerHandler for Handler {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder().enable_tools().build();
        ServerConfig::new(capabilities)
            .with_server_info(
                Implementation::new("avarx", env!("CARGO_PKG_VERSION"))
                    .with_title("Avarx")
                    .with_description(env!("CARGO_PKG_DESCRIPTION")),
            )
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        self.asking(&context).await?;
        Ok(ListToolsResult::with_all_items(tools::ALL.iter().map(described).collect()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let asking = self.asking(&context).await?;
        let context = Context { app: &self.app, caller: &asking.agent, address: &asking.address };
        let arguments = request.arguments.map_or(Value::Null, Value::Object);
        let result = match tools::call(&context, &request.name, arguments).await {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            // The AI reads these and can do better next time.
            Err(error) if error.is_for_the_caller() => {
                CallToolResult::error(vec![ContentBlock::text(error.to_string())])
            }
            Err(error) => return Err(ErrorData::internal_error(error.to_string(), None)),
        };
        Ok(result.into())
    }
}

fn described(tool: &tools::Tool) -> Tool {
    let annotations = ToolAnnotations::with_title(tool.title)
        .read_only(!tool.writes)
        .destructive(false)
        .open_world(false);
    let mut described = Tool::new(tool.name, tool.description, tool.schema.clone())
        .with_title(tool.title)
        .with_annotations(annotations);
    if tool.name == "start" {
        // Programs that load tools only when they need them would miss it.
        let mut meta = MetaObject::new();
        meta.0.insert("anthropic/alwaysLoad".into(), Value::Bool(true));
        described = described.with_meta(meta);
    }
    described
}

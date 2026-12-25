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
        CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
        GetPromptRequestParams, GetPromptResponse, GetPromptResult, GetSkillRequestParams,
        GetSkillResult, Implementation, ListPromptsResult, ListResourcesResult, ListSkillsResult,
        ListToolsResult, MetaObject, PaginatedRequestParams, Prompt, PromptArgument, PromptMessage,
        ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource, ResourceContents,
        Role, SKILLS_EXTENSION_ID, ServerCapabilities, ServerConfig, Skill, SkillFrontmatter,
        SkillResource, SkillResources, Tool, ToolAnnotations,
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
    skills,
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

    /// The skills this caller can use.
    async fn skills(
        &self,
        context: &RequestContext<RoleServer>,
    ) -> Result<Vec<skills::Skill>, ErrorData> {
        let asking = self.asking(context).await?;
        skills::offered(&self.app, &asking.agent)
            .await
            .map_err(|error| ErrorData::internal_error(error.to_string(), None))
    }
}

impl ServerHandler for Handler {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_prompts()
            .enable_resources()
            .enable_skills()
            .build();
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

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        let skills = self.skills(&context).await?;
        let mut result = ListSkillsResult::with_all_items(skills.iter().map(offered).collect());
        result.ttl_ms = Some(FRESH_FOR_MS);
        result.cache_scope = Some(CacheScope::Private);
        Ok(result)
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        let skills = self.skills(&context).await?;
        let skill = skills.iter().find(|skill| uri(skill, "SKILL.md") == request.uri);
        let skill = skill
            .ok_or_else(|| ErrorData::invalid_params(format!("no skill at {}", request.uri), None))?;
        Ok(GetSkillResult::new(offered(skill))
            .with_ttl_ms(FRESH_FOR_MS)
            .with_cache_scope(CacheScope::Private))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let skills = self.skills(&context).await?;
        let resources = skills.iter().map(|skill| {
            Resource::new(uri(skill, "SKILL.md"), skill.name.clone())
                .with_description(skill.description.clone())
                .with_mime_type("text/markdown")
        });
        Ok(ListResourcesResult::with_all_items(resources.collect()))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let skills = self.skills(&context).await?;
        let file = skills.iter().find_map(|skill| {
            skill.files.iter().find(|(path, _)| uri(skill, path) == request.uri).map(|(_, text)| text)
        });
        let text = file
            .ok_or_else(|| ErrorData::resource_not_found(format!("nothing at {}", request.uri), None))?;
        let contents = ResourceContents::text(text, &request.uri).with_mime_type("text/markdown");
        Ok(ReadResourceResult::new(vec![contents]).into())
    }

    /// The same skills as commands, for programs that do not know skills. With
    /// both, everything would be there twice.
    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        let knows_skills = context
            .client_capabilities()
            .and_then(|capabilities| capabilities.extensions)
            .is_some_and(|extensions| extensions.contains_key(SKILLS_EXTENSION_ID));
        let skills = if knows_skills { Vec::new() } else { self.skills(&context).await? };
        let prompts = skills.iter().map(|skill| {
            let more =
                PromptArgument::new("what").with_description("Anything to add, such as which part.");
            Prompt::new(&skill.name, Some(&skill.description), Some(vec![more]))
        });
        Ok(ListPromptsResult::with_all_items(prompts.collect()))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        let skills = self.skills(&context).await?;
        let skill = skills.iter().find(|skill| skill.name == request.name);
        let skill = skill
            .ok_or_else(|| ErrorData::invalid_params(format!("no prompt {:?}", request.name), None))?;
        let what = request.arguments.as_ref().and_then(|arguments| arguments.get("what")?.as_str());
        let text = match what {
            Some(what) => format!("{}\n\nThe person added: {what}", skill.instructions()),
            None => skill.instructions().to_owned(),
        };
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, text)]).into())
    }
}

fn uri(skill: &skills::Skill, path: &str) -> String {
    format!("skill://{}/{path}", skill.name)
}

fn offered(skill: &skills::Skill) -> Skill {
    let files = skill
        .files
        .iter()
        .map(|(path, text)| SkillResource::from_bytes(uri(skill, path), text.as_bytes()))
        .collect();
    let head = SkillFrontmatter::new(&skill.name, &skill.description);
    Skill::new(uri(skill, "SKILL.md"), head, SkillResources::Files(files))
}

/// Skills may change at any time, and differ from person to person.
const FRESH_FOR_MS: u64 = 60_000;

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

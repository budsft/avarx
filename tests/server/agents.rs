use avarx::auth::Role;
use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::support::Client;

#[tokio::test]
async fn an_ai_finds_its_project_by_folder_and_repository() {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    let here =
        json!({ "folder": "/home/vera/code/harbour", "repo": "git@github.com:my-org/harbour.git" });

    let unknown = agent.call("start", here.clone()).await;
    assert!(unknown.contains("create: true"), "{unknown}");
    assert_eq!(vera.get("/api/projects").await.json, json!([]));

    let mut create = here.clone();
    create["create"] = json!(true);
    let created = agent.call("start", create).await;
    assert!(created.contains("`harbour`") && created.contains("http://avarx.test/harbour"), "{created}");

    // From a folder inside it, from another clone, and by name.
    for whereabouts in [
        json!({ "folder": "/home/vera/code/harbour/web/src" }),
        json!({ "folder": "/tmp/clone", "repo": "https://github.com/my-org/harbour" }),
        json!({ "folder": "/tmp/clone" }),
        json!({ "project": "Harbour" }),
    ] {
        let known = agent.call("start", whereabouts.clone()).await;
        assert!(known.contains("`harbour`"), "{whereabouts}: {known}");
    }
    // A neighbour whose name only begins the same.
    let other = agent.call("start", json!({ "folder": "/home/vera/code/harbour2" })).await;
    assert!(other.contains("does not know"), "{other}");
    let wrong = agent.try_call("start", json!({ "project": "trolley" })).await.unwrap_err();
    assert!(wrong.contains("there are: harbour"), "{wrong}");
}

#[tokio::test]
async fn mcp_lists_and_calls_the_same_tools() {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    let discovered = agent.mcp("server/discover", json!({})).await.ok().json;
    assert!(discovered["result"]["instructions"].as_str().unwrap().contains("`start`"), "{discovered}");

    let tools = agent.mcp("tools/list", json!({})).await.ok().json;
    let start = &tools["result"]["tools"][0];
    assert_eq!(start["name"], "start");
    assert_eq!(start["_meta"]["anthropic/alwaysLoad"], true);
    assert_eq!(start["inputSchema"]["type"], "object");

    let arguments = json!({ "folder": "/code/boat", "create": true });
    let called =
        agent.mcp("tools/call", json!({ "name": "start", "arguments": arguments })).await.ok().json;
    assert!(called["result"]["content"][0]["text"].as_str().unwrap().contains("`boat`"), "{called}");

    // A mistake is an answer the AI can read, not a failure of the protocol.
    let arguments = json!({ "folderr": "/code/boat" });
    let refused =
        agent.mcp("tools/call", json!({ "name": "start", "arguments": arguments })).await.ok().json;
    assert_eq!(refused["result"]["isError"], true);
    assert!(refused["result"]["content"][0]["text"].as_str().unwrap().contains("folderr"), "{refused}");

    let tokens = vera.get("/api/account/tokens").await.ok().json;
    assert_eq!(tokens[0]["client"], "Test Agent 1.0");
}

#[tokio::test]
async fn a_token_ends_with_its_revocation_and_never_exceeds_its_person() {
    let mut vera = Client::signed_in().await;
    let mut viewer = vera.with_person("noah", Role::Viewer).await;
    let create = json!({ "folder": "/code/boat", "create": true });
    let refused = viewer.agent().await.try_call("start", create.clone()).await.unwrap_err();
    assert!(refused.contains("role"), "{refused}");
    let reader =
        vera.agent_with(json!({ "name": "Reader", "access": "read", "sensitive": false })).await;
    assert!(reader.try_call("start", create.clone()).await.unwrap_err().contains("token"));

    let agent = vera.agent().await;
    agent.call("start", create).await;
    // The web app's own addresses are not for tokens.
    let settings = agent.request(Method::GET, "/api/account/tokens", None).await;
    assert_eq!(settings.status, StatusCode::UNAUTHORIZED);

    let tokens = vera.get("/api/account/tokens").await.ok().json;
    for token in tokens.as_array().unwrap() {
        vera.delete(&format!("/api/account/tokens/{}", token["id"])).await.ok();
    }
    let reply = agent.mcp("tools/list", json!({})).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.headers["www-authenticate"], "Bearer");
}

#[tokio::test]
async fn an_ai_can_learn_everything_from_the_address() {
    let mut client = Client::start().await;
    let text = client.get("/llms.txt").await.ok().text();
    assert!(text.contains("http://avarx.test/mcp") && text.contains("`start`"), "{text}");
    // Otherwise a program would take the web app for a way to sign in.
    let reply = client.get("/.well-known/oauth-protected-resource/mcp").await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

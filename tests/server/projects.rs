use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::json;

use crate::support::Client;

#[tokio::test]
async fn projects_are_added_changed_and_deleted() {
    let mut vera = Client::signed_in().await;
    let input = json!({ "name": "Harbour 2", "repoUrl": "git@github.com:my-org/harbour.git" });
    let project = vera.post("/api/projects", input).await.ok().json;
    assert_eq!(project["slug"], "harbour-2");
    assert_eq!(project["repoUrl"], "https://github.com/my-org/harbour");

    // An address of the app is not taken by a project of that name.
    let settings = vera.post("/api/projects", json!({ "name": "Settings" })).await.ok().json;
    assert_eq!(settings["slug"], "settings-2");

    let change = json!({ "name": "Harbour", "summary": "A timeline.", "repoUrl": "" });
    let changed = vera.put("/api/projects/harbour-2", change).await.ok().json;
    assert_eq!((&changed["slug"], &changed["name"]), (&json!("harbour-2"), &json!("Harbour")));

    vera.delete("/api/projects/settings-2").await.ok();
    let cards = vera.get("/api/projects").await.ok().json;
    assert_eq!(cards.as_array().unwrap().len(), 1);
    assert_eq!(cards[0]["files"], 0);
    let activity = vera.get("/api/activity?project=harbour-2").await.ok().json;
    assert_eq!(activity[0]["action"], "added-project");
}

#[tokio::test]
async fn a_role_limits_what_a_person_can_do() {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let mut editor = vera.with_person("mona", Role::Editor).await;
    let mut viewer = vera.with_person("noah", Role::Viewer).await;

    viewer.get("/api/projects/boat").await.ok();
    let change = json!({ "name": "Boat stop" });
    assert_eq!(viewer.put("/api/projects/boat", change.clone()).await.status, StatusCode::FORBIDDEN);
    editor.put("/api/projects/boat", change).await.ok();
    assert_eq!(editor.delete("/api/projects/boat").await.status, StatusCode::FORBIDDEN);
    vera.delete("/api/projects/boat").await.ok();
}

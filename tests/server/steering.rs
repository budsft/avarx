//! Rules, skills and suggestions: what tells an AI what to do.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::support::Client;

fn skill(name: &str, text: &str) -> String {
    format!("---\nname: {name}\ndescription: How we do {name}.\n---\n\n{text}\n")
}

#[tokio::test]
async fn an_ai_gets_the_rules_for_where_it_works() {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let agent = vera.agent().await;
    let hook = "/api/v1/rules?folder=/code/boat&repo=";
    assert_eq!(agent.request(Method::GET, hook, None).await.ok().text(), "");

    vera.put("/api/rules", json!({ "body": "Never push.\r\n", "updatedAt": null })).await.ok();
    vera.put("/api/projects/boat/rules", json!({ "body": "Use cargo.", "updatedAt": null })).await.ok();
    // Saved by somebody else meanwhile.
    let late = json!({ "body": "Push often.", "updatedAt": null });
    assert_eq!(vera.put("/api/rules", late).await.status, StatusCode::CONFLICT);

    let known = agent.call("start", json!({ "folder": "/code/boat", "project": "boat" })).await;
    assert!(
        known.contains("Never push.") && known.contains("# Rules for Boat\n\nUse cargo."),
        "{known}"
    );
    let short = agent.call("start", json!({ "project": "boat", "knows_rules": true })).await;
    assert!(!short.contains("Never push."), "{short}");

    let elsewhere = agent.request(Method::GET, hook, None).await.ok().text();
    assert_eq!(elsewhere, "# Rules for every project\n\nNever push.");
    let folder = json!({ "folder": "/code/boat", "create": true, "name": "Boat 2" });
    agent.call("start", folder).await;
    let own = json!({ "body": "Always walk.\n".repeat(1_000), "updatedAt": null });
    vera.put("/api/projects/boat-2/rules", own).await.ok();
    let here = agent.request(Method::GET, hook, None).await.ok().text();
    assert!(here.len() < 10_000 && here.contains("Never push."), "{}", here.len());
    assert!(here.contains("longer than what fits") && here.contains("`boat-2`"), "{here}");
}

#[tokio::test]
async fn skills_of_these_people_are_handed_out_next_to_ours() {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let agent = vera.agent().await;
    let files = json!([
        { "path": "SKILL.md", "content": skill("release", "Read notes.md first.") },
        { "path": "notes.md", "content": "Tag it." },
    ]);
    let input = json!({ "project": "boat", "enabled": true, "files": files, "updatedAt": null });
    assert_eq!(vera.post("/api/skills", input.clone()).await.ok().json, "release");
    assert_eq!(vera.post("/api/skills", input).await.status, StatusCode::CONFLICT);
    for (path, content) in [
        ("SKILL.md", skill("vibemap", "Ours.")),
        ("SKILL.md", skill("new", "Text.")),
        ("SKILL.md", "No head.".into()),
        ("../SKILL.md", skill("fine", "Text.")),
    ] {
        let mut files = vec![json!({ "path": path, "content": content })];
        if path != "SKILL.md" {
            files.push(json!({ "path": "SKILL.md", "content": skill("fine", "Text.") }));
        }
        let input = json!({ "project": null, "enabled": true, "files": files, "updatedAt": null });
        assert_eq!(vera.post("/api/skills", input).await.status, StatusCode::BAD_REQUEST, "{path}");
    }

    let listed = agent.mcp("skills/list", json!({})).await.ok().json;
    let names: Vec<_> =
        listed["result"]["skills"].as_array().unwrap().iter().map(|skill| &skill["uri"]).collect();
    assert_eq!(names[0], "skill://release/SKILL.md", "{listed}");
    assert!(names.contains(&&json!("skill://vibemap/SKILL.md")), "{listed}");
    assert!(listed.to_string().contains("Only for the project Boat."), "{listed}");
    let notes =
        agent.mcp("resources/read", json!({ "uri": "skill://release/notes.md" })).await.ok().json;
    assert_eq!(notes["result"]["contents"][0]["text"], "Tag it.");
    let read = agent.call("skill_read", json!({ "name": "release" })).await;
    assert!(read.starts_with("Read notes.md first.") && read.contains("notes.md"), "{read}");
    assert!(agent.call("start", json!({ "project": "boat" })).await.contains("- release: How we do"));

    // Switched off, nobody gets it. The person still can edit it.
    let mut text = vera.get("/api/skills/release").await.ok().json;
    text["enabled"] = json!(false);
    vera.put("/api/skills/release", text).await.ok();
    assert!(agent.try_call("skill_read", json!({ "name": "release" })).await.is_err());
    assert_eq!(vera.get("/api/skills").await.ok().json[0]["name"], "release");
    vera.delete("/api/skills/release").await.ok();
    assert_eq!(vera.get("/api/skills/release").await.status, StatusCode::NOT_FOUND);
    assert_eq!(vera.get("/api/skills/vibemap").await.ok().json["updatedAt"], json!(null));
}

#[tokio::test]
async fn a_person_decides_on_what_an_ai_suggests() {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    vera.put("/api/rules", json!({ "body": "Never push.", "updatedAt": null })).await.ok();
    let agent = vera.agent().await;

    let idea = |old: &str, new: &str| json!({ "target": "rules", "edits": [{ "old": old, "new": new }], "reason": "It is asked for daily." });
    assert!(agent.try_call("suggest", idea("Never pull", "x")).await.unwrap_err().contains("not in"));
    agent.call("suggest", idea("Never push.", "Never push on Fridays.")).await;
    let replaced = agent.call("suggest", idea("Never push.", "Push only when asked.")).await;
    assert!(replaced.contains("earlier"), "{replaced}");
    let new_skill =
        json!({ "target": "skill", "body": skill("release", "Tag it."), "reason": "You did it twice." });
    agent.call("suggest", new_skill).await;
    let ours = json!({ "target": "skill", "which": "vibemap", "body": "Mine.", "reason": "Better." });
    assert!(agent.try_call("suggest", ours).await.unwrap_err().contains("comes with Avarx"));
    let broken = json!({ "target": "skill", "body": "Tag it.", "reason": "You did it twice." });
    assert!(agent.try_call("suggest", broken).await.unwrap_err().contains("---"));

    let rules = vera.get("/api/rules").await.ok().json;
    assert_eq!(rules["body"], "Never push.", "nothing changes before a person agrees");
    let open = vera.get("/api/suggestions").await.ok().json;
    assert_eq!(open.as_array().unwrap().len(), 2);
    assert_eq!((&open[0]["current"], &open[0]["isOld"]), (&json!("Never push."), &json!(false)));
    // An AI with a token does not get to the decision.
    let accept = format!("/api/suggestions/{}/accept", open[0]["id"]);
    let refused = agent.request(Method::POST, &accept, Some(json!({ "body": "Push." }))).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);

    vera.put("/api/rules", json!({ "body": "Ask.", "updatedAt": rules["updatedAt"] })).await.ok();
    let open = vera.get("/api/suggestions").await.ok().json;
    assert_eq!((&open[0]["current"], &open[0]["isOld"]), (&json!("Ask."), &json!(true)));
    // Corrected on the way.
    vera.post(&accept, json!({ "body": "Ask first." })).await.ok();
    assert_eq!(vera.get("/api/rules").await.ok().json["body"], "Ask first.");
    vera.post(&format!("/api/suggestions/{}/decline", open[1]["id"]), json!({})).await.ok();
    assert_eq!(vera.get("/api/suggestions").await.ok().json, json!([]));
    assert_eq!(vera.get("/api/skills/release").await.status, StatusCode::NOT_FOUND);
}

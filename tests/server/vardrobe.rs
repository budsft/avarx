use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::Client;

fn button(name: &str) -> Value {
    json!({
        "project": "boat",
        "name": name,
        "kind": "button",
        "tags": ["Ghost", "hover"],
        "summary": "Only its edge is there until you point at it.",
        "how_to": "Give it a dark ground.",
        "html": "<button class=\"ghost\">Next stop</button>",
        "css": ".ghost { border: 1px solid }",
        "stage": "dark",
        "source_path": "web/button.tsx",
        "files": [{ "path": "web/button.tsx", "content": "export const Button = () => null" }],
    })
}

async fn with_projects() -> Client {
    let mut vera = Client::signed_in().await;
    for name in ["Boat", "Tram"] {
        vera.post("/api/projects", json!({ "name": name })).await.ok();
    }
    vera
}

#[tokio::test]
async fn a_piece_is_cut_out_found_and_taken_into_another_project() {
    let mut vera = with_projects().await;
    let agent = vera.agent().await;
    let saved = agent.call("vardrobe_save", button("Ghost button")).await;
    assert!(saved.contains("No. 1") && saved.contains("http://avarx.test/vardrobe/1"), "{saved}");
    assert!(
        agent.try_call("vardrobe_save", button("ghost button")).await.unwrap_err().contains("number: 1")
    );

    let found = agent.call("vardrobe_find", json!({ "find": "ghost dark" })).await;
    assert!(found.contains("Nothing fits"), "{found}");
    let found = agent.call("vardrobe_find", json!({ "find": "GHOST edge", "kind": "button" })).await;
    assert!(found.contains("No. 1, button: Ghost button (Boat) [ghost, hover]"), "{found}");
    let piece = agent.call("vardrobe_get", json!({ "number": 1, "into": "tram" })).await;
    for part in ["Give it a dark ground.", ".ghost { border", "Original: web/button.tsx", "Next stop"] {
        assert!(piece.contains(part), "{part}: {piece}");
    }

    let shown = vera.get("/api/vardrobe/1").await.ok().json;
    assert_eq!(shown["usedIn"], json!([["tram", "Tram"]]));
    assert_eq!((&shown["project"], &shown["runs"]), (&json!(["boat", "Boat"]), &json!(true)));
    // Correcting a part leaves the rest.
    agent
        .call("vardrobe_save", json!({ "project": "boat", "number": 1, "css": ".ghost { border: 0 }" }))
        .await;
    let shown = vera.get("/api/vardrobe/1").await.ok().json;
    assert_eq!(
        (&shown["css"], &shown["tags"]),
        (&json!(".ghost { border: 0 }"), &json!(["ghost", "hover"]))
    );
    assert_eq!(shown["files"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_preview_is_shut_in_and_only_for_members() {
    let mut vera = with_projects().await;
    vera.agent().await.call("vardrobe_save", button("Ghost button")).await;
    let preview = vera.get("/api/vardrobe/1/preview?stage=light&fit=true").await.ok();
    let policy = preview.headers["content-security-policy"].to_str().unwrap();
    assert!(policy.starts_with("sandbox allow-scripts; default-src 'none'"), "{policy}");
    assert!(!policy.contains("allow-same-origin") && !policy.contains("connect-src"), "{policy}");
    assert_eq!(preview.headers.get_all("content-security-policy").iter().count(), 1);
    assert!(preview.text().contains("color-scheme: light"), "{}", preview.text());

    let mut nobody = vera.clone();
    nobody.post("/api/logout", json!({})).await.ok();
    assert_eq!(nobody.get("/api/vardrobe/1/preview").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn numbers_are_never_given_twice_and_pieces_outlive_their_project() {
    let mut vera = with_projects().await;
    let mut noah = vera.with_person("noah", Role::Viewer).await;
    let agent = vera.agent().await;
    agent.call("vardrobe_save", button("One")).await;
    agent.call("vardrobe_save", button("Two")).await;
    assert_eq!(noah.delete("/api/vardrobe/2").await.status, StatusCode::FORBIDDEN);
    vera.delete("/api/vardrobe/2").await.ok();
    assert!(agent.call("vardrobe_save", button("Three")).await.contains("No. 3"));

    vera.delete("/api/projects/boat").await.ok();
    let cards = vera.get("/api/vardrobe").await.ok().json;
    let numbers: Vec<_> = cards.as_array().unwrap().iter().map(|card| &card["number"]).collect();
    assert_eq!(numbers, [3, 1]);
    assert_eq!(cards[0]["project"], json!([null, "Boat"]));

    let text = json!({ "name": "First", "kind": "effect", "tags": ["Old One"], "summary": "", "howTo": "", "stage": "light" });
    vera.put("/api/vardrobe/1", text.clone()).await.ok();
    assert_eq!(noah.put("/api/vardrobe/1", text).await.status, StatusCode::FORBIDDEN);
    let first = vera.get("/api/vardrobe/1").await.ok().json;
    assert_eq!((&first["kind"], &first["tags"]), (&json!("effect"), &json!(["old-one"])));
}

#[tokio::test]
async fn what_a_browser_cannot_run_has_a_picture() {
    let mut vera = with_projects().await;
    let agent = vera.agent().await;
    let mut dial = json!({ "project": "boat", "name": "Dial", "kind": "input" });
    assert!(agent.try_call("vardrobe_save", dial.clone()).await.unwrap_err().contains("`picture`"));
    dial["picture"] = json!("PHN2Zz4=");
    assert!(agent.try_call("vardrobe_save", dial.clone()).await.unwrap_err().contains("AVIF"));
    dial["picture"] = json!("data:image/png;base64,iVBORw0KGgo=");
    assert!(agent.try_call("vardrobe_save", dial.clone()).await.unwrap_err().contains("AVIF"));
    dial["picture"] = json!("data:image/jxl;base64,/wr6LA==");
    agent.call("vardrobe_save", dial).await;
    let card = &vera.get("/api/vardrobe").await.ok().json[0];
    assert_eq!((&card["runs"], &card["hasPicture"]), (&json!(false), &json!(true)));
    let picture = vera.get("/api/vardrobe/1/picture").await.ok();
    assert_eq!(picture.headers["content-type"], "image/jxl");
    assert_eq!(picture.bytes, b"\xff\x0a\xfa\x2c");
}

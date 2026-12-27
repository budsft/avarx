use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::json;

use crate::support::Client;

const PAGE: &str = "/api/projects/boat/varchive";

async fn with_bus() -> Client {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    vera
}

#[tokio::test]
async fn sensitive_pages_stay_hidden_from_an_ai_that_may_not_see_them() {
    let mut vera = with_bus().await;
    let secret = json!({ "title": "Contracts", "body": "The depot pays 4000.", "sensitive": true });
    vera.post(PAGE, secret).await.ok();
    let open = json!({ "title": "Deployment", "body": "See [[Contracts]].", "sensitive": false });
    vera.post(PAGE, open).await.ok();

    let agent = vera.agent().await;
    let trusted =
        vera.agent_with(json!({ "name": "Trusted", "access": "write", "sensitive": true })).await;
    let project = json!({ "project": "boat" });
    let list = agent.call("varchive_read", project.clone()).await;
    assert!(list.contains("Deployment") && list.contains("1 that you are not allowed"), "{list}");
    assert!(!list.contains("Contracts"), "{list}");
    assert!(!agent.call("start", project.clone()).await.contains("Contracts"));
    assert!(
        agent
            .call("varchive_read", json!({ "project": "boat", "find": "4000" }))
            .await
            .contains("No page")
    );
    let page = json!({ "project": "boat", "page": "Contracts" });
    assert!(agent.try_call("varchive_read", page.clone()).await.unwrap_err().contains("sensitive"));
    let change = json!({ "project": "boat", "page": "contracts", "body": "Nothing." });
    assert!(agent.try_call("varchive_write", change).await.is_err());

    assert!(trusted.call("varchive_read", page).await.contains("4000"));
    // It may read the page, but not open it for everybody else.
    let opened = json!({ "project": "boat", "page": "contracts", "body": "Old.", "sensitive": false });
    trusted.call("varchive_write", opened).await;
    assert_eq!(vera.get(&format!("{PAGE}/contracts")).await.ok().json["sensitive"], true);

    // Neither a viewer nor the front page says more.
    let mut noah = vera.with_person("noah", Role::Viewer).await;
    let list = noah.get(PAGE).await.ok().json;
    assert_eq!((list["pages"].as_array().unwrap().len(), &list["hidden"]), (1, &json!(1)));
    assert_eq!(list["pages"][0]["mentions"]["pages"], json!([]));
    assert_eq!(noah.get(&format!("{PAGE}/contracts")).await.status, StatusCode::FORBIDDEN);
    assert!(!noah.get("/api/activity").await.ok().text().contains("Contracts"));
}

#[tokio::test]
async fn a_page_that_becomes_sensitive_takes_its_titles_off_the_front_page() {
    let mut vera = with_bus().await;
    vera.post("/api/projects", json!({ "name": "Tram" })).await.ok();
    let page = |title: &str| json!({ "title": title, "body": "Text.", "sensitive": false });
    vera.post(PAGE, page("Sale to Mona")).await.ok();
    vera.post(PAGE, page("Deployment")).await.ok();
    vera.post("/api/projects/tram/varchive", page("Sale to Mona")).await.ok();
    let address = format!("{PAGE}/sale-to-mona");
    for (title, sensitive) in [("Sale of the depot", false), ("Contracts", true)] {
        let updated_at = vera.get(&address).await.ok().json["updatedAt"].clone();
        let text =
            json!({ "title": title, "body": "Text.", "sensitive": sensitive, "updatedAt": updated_at });
        vera.put(&address, text).await.ok();
    }

    let mut noah = vera.with_person("noah", Role::Viewer).await;
    let boat = noah.get("/api/activity?project=boat").await.ok().text();
    assert!(!boat.contains("Sale") && !boat.contains("Contracts"), "{boat}");
    assert!(boat.contains("a sensitive page") && boat.contains("Deployment"), "{boat}");
    // Another project may have an open page with the same title.
    let tram = noah.get("/api/activity?project=tram").await.ok().text();
    assert!(tram.contains("Sale to Mona"), "{tram}");
}

#[tokio::test]
async fn an_ai_changes_parts_of_a_page_and_what_it_said_before_is_kept() {
    let mut vera = with_bus().await;
    let agent = vera.agent().await;
    let page = json!({ "project": "boat", "title": "Deployment", "body": "Runs on the old server.\n\nAsk Mona." });
    let added = agent.call("varchive_write", page.clone()).await;
    assert!(added.contains("http://avarx.test/boat/varchive/deployment"), "{added}");
    let again = agent.try_call("varchive_write", page).await.unwrap_err();
    assert!(again.contains("already") && again.contains("`edits`"), "{again}");

    let edits =
        json!([{ "old": "old server", "new": "new server" }, { "old": "", "new": "Never on Fridays." }]);
    agent
        .call("varchive_write", json!({ "project": "boat", "page": "Deployment", "edits": edits }))
        .await;
    let page = vera.get(&format!("{PAGE}/deployment")).await.ok().json;
    assert_eq!(page["body"], "Runs on the new server.\n\nAsk Mona.\n\nNever on Fridays.");
    assert_eq!(page["via"], "Claude");
    let versions = vera.get(&format!("{PAGE}/deployment/versions")).await.ok().json;
    assert_eq!(versions[0]["body"], "Runs on the old server.\n\nAsk Mona.");
    let wrong =
        json!({ "project": "boat", "page": "Deployment", "edits": [{ "old": "Noah", "new": "Vera" }] });
    assert!(agent.try_call("varchive_write", wrong).await.unwrap_err().contains("nothing was changed"));

    // A program that was not restarted since the last update still has the old names.
    let old = agent.try_call("wiki_read", json!({ "project": "boat" })).await.unwrap_err();
    assert!(old.contains("restart the program"), "{old}");

    // A person who still has the old text on screen does not write over this.
    let mut late = json!({ "title": "Deployment", "body": "Mine.", "sensitive": false, "updatedAt": 5 });
    assert_eq!(vera.put(&format!("{PAGE}/deployment"), late.clone()).await.status, StatusCode::CONFLICT);
    late["updatedAt"] = page["updatedAt"].clone();
    vera.put(&format!("{PAGE}/deployment"), late).await.ok();
    // Renamed pages keep their address, and links to the old title work.
    let page = vera.get(&format!("{PAGE}/deployment")).await.ok().json;
    let renamed = json!({ "title": "Going live", "body": "Mine.", "sensitive": false, "updatedAt": page["updatedAt"] });
    vera.put(&format!("{PAGE}/deployment"), renamed).await.ok();
    let link = json!({ "title": "Start", "body": "First [[deployment]], then [[going live]] and [[nothing]].", "sensitive": false });
    vera.post(PAGE, link).await.ok();
    let start = vera.get(&format!("{PAGE}/start")).await.ok().json;
    assert_eq!(
        start["mentions"]["pages"],
        json!([["deployment", "deployment"], ["going live", "deployment"]])
    );
    // Saving the same again is no change.
    let versions = format!("{PAGE}/start/versions");
    let same = json!({ "title": "Start", "body": start["body"], "sensitive": false, "updatedAt": start["updatedAt"] });
    vera.put(&format!("{PAGE}/start"), same).await.ok();
    assert_eq!(vera.get(&versions).await.ok().json, json!([]));
    // Only a person deletes a page.
    vera.delete(&format!("{PAGE}/deployment")).await.ok();
    assert_eq!(vera.get(&format!("{PAGE}/deployment")).await.status, StatusCode::NOT_FOUND);
}

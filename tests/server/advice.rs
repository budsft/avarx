use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{Agent, Client};

const ADVICE: &str = "/api/projects/boat/advice";

async fn with_map() -> (Client, Agent) {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    agent.call("start", json!({ "folder": "/code/boat", "create": true, "name": "Boat" })).await;
    let map = json!({
        "project": "boat",
        "regions": ["storage | Storage | Keeps everything."],
        "files": [
            "src/db.rs | storage | Database access | Opens the file.",
            "src/config.rs | storage | Settings | Says where the file lies.",
        ],
    });
    agent.call("map_write", map).await;
    (vera, agent)
}

fn piece(weight: &str, title: &str) -> Value {
    json!({ "weight": weight, "title": title, "text": "See `src/db.rs`, and why.", "places": ["src/db.rs"] })
}

async fn give(agent: &Agent, advice: Value) -> Result<String, String> {
    agent.try_call("advice_write", json!({ "project": "boat", "advice": advice })).await
}

fn numbers(list: &Value) -> Vec<(i64, String)> {
    let advice =
        |one: &Value| (one["number"].as_i64().unwrap(), one["state"].as_str().unwrap().to_owned());
    list.as_array().unwrap().iter().map(advice).collect()
}

#[tokio::test]
async fn advice_gets_a_number_and_says_what_it_is_about() {
    let (mut vera, agent) = with_map().await;
    let mut data = piece("fix", "Keep the data folder out of git.");
    data["places"] = json!(["./src/db.rs", "Storage", ".gitignore"]);
    let saved =
        give(&agent, json!([piece("know", "Everything leans on the errors"), data])).await.unwrap();
    assert!(saved.contains("- advice 2: Keep the data folder out of git"), "{saved}");
    assert!(saved.contains("not marked there: .gitignore"), "{saved}");
    assert!(
        saved.contains("http://avarx.test/boat/advice") && saved.contains("look into advice 1"),
        "{saved}"
    );

    // What matters most comes first, and leads to the map.
    let list = vera.get(ADVICE).await.ok().json;
    assert_eq!(numbers(&list), [(2, "open".into()), (1, "open".into())]);
    assert_eq!(list[0]["title"], "Keep the data folder out of git");
    assert_eq!(
        list[0]["places"],
        json!([{ "key": "src/db.rs", "title": "Database access" }, { "key": "region:storage", "title": "Storage" }])
    );
    assert_eq!(list[0]["mentions"]["places"], json!(["src/db.rs"]));
    let latest = &vera.get("/api/activity?project=boat").await.ok().json[0];
    assert_eq!((&latest["action"], &latest["count"]), (&json!("advised"), &json!(2)));

    // An AI that begins here hears of what there is to do, and that it has to be asked.
    let start = agent.call("start", json!({ "project": "boat" })).await;
    assert!(
        start.contains("when you are asked to") && start.contains("advice 2, worth fixing"),
        "{start}"
    );
    assert!(!start.contains("leans on"), "{start}");
    let read = agent.call("advice_read", json!({ "project": "boat", "number": 2 })).await;
    for part in
        ["# Advice 2: Keep", "worth fixing, open", "- src/db.rs (Database access)", "advice_update"]
    {
        assert!(read.contains(part), "{part}: {read}");
    }
    assert!(agent.try_call("advice_read", json!({ "project": "boat", "number": 9 })).await.is_err());
}

#[tokio::test]
async fn an_ai_looks_into_it_and_does_not_bring_it_up_again() {
    let (mut vera, agent) = with_map().await;
    give(&agent, json!([piece("fix", "One"), piece("improve", "Two")])).await.unwrap();
    let update = async |number: i64, state: &str, note: Option<&str>| {
        let news = json!([{ "number": number, "state": state, "note": note }]);
        agent.try_call("advice_update", json!({ "project": "boat", "advice": news })).await
    };
    update(1, "doing", None).await.unwrap();
    assert_eq!(vera.get(ADVICE).await.ok().json[0]["state"], "doing");
    assert!(update(1, "done", Some(" ")).await.unwrap_err().contains("`note` of advice 1"));
    update(1, "done", Some("It is somewhere else now, see `src/config.rs`.")).await.unwrap();
    let done = &vera.get(ADVICE).await.ok().json[1];
    assert_eq!(done["mentions"]["places"], json!(["src/db.rs", "src/config.rs"]));
    let left = update(2, "dropped", Some("It is on purpose.")).await.unwrap();
    assert!(left.contains("No advice is open"), "{left}");

    let list = agent.call("advice_read", json!({ "project": "boat" })).await;
    assert!(
        list.contains("Settled") && list.contains("- advice 2, dropped: Two. It is on purpose."),
        "{list}"
    );
    assert!(!agent.call("start", json!({ "project": "boat" })).await.contains("advice 2"));
    let again =
        give(&agent, json!([piece("improve", "Three"), piece("improve", "two")])).await.unwrap_err();
    assert!(again.contains("advice 2") && again.contains("It is on purpose."), "{again}");
    assert_eq!(vera.get(ADVICE).await.ok().json.as_array().unwrap().len(), 2, "all of it or nothing");

    // With something new to say, it is open again under its old number.
    let mut news = piece("fix", "Two");
    news["number"] = json!(2);
    give(&agent, json!([news, piece("improve", "Three")])).await.unwrap();
    let list = vera.get(ADVICE).await.ok().json;
    assert_eq!(numbers(&list), [(2, "open".into()), (3, "open".into()), (1, "done".into())]);
    assert_eq!((&list[0]["note"], &list[2]["updatedBy"]), (&json!(""), &json!(["vera", "Claude"])));
}

#[tokio::test]
async fn people_settle_and_delete_advice_themselves() {
    let (mut vera, agent) = with_map().await;
    let mut noah = vera.with_person("noah", Role::Viewer).await;
    give(&agent, json!([piece("fix", "One"), piece("fix", "Two")])).await.unwrap();
    let one = format!("{ADVICE}/1");
    let drop = json!({ "state": "dropped", "note": null });
    assert_eq!(noah.put(&one, drop.clone()).await.status, StatusCode::FORBIDDEN);
    vera.put(&one, drop).await.ok();
    vera.put(&one, json!({ "state": "open", "note": "Not yet." })).await.ok();
    assert_eq!(numbers(&vera.get(ADVICE).await.ok().json), [(1, "open".into()), (2, "open".into())]);
    assert_eq!(noah.delete(&one).await.status, StatusCode::FORBIDDEN);
    vera.delete(&one).await.ok();
    assert_eq!(vera.delete(&one).await.status, StatusCode::NOT_FOUND);
    // Its number stays empty.
    give(&agent, json!([piece("fix", "One")])).await.unwrap();
    assert_eq!(numbers(&vera.get(ADVICE).await.ok().json), [(2, "open".into()), (3, "open".into())]);

    let many: Vec<_> = (0..29).map(|number| piece("improve", &format!("More {number}"))).collect();
    assert!(give(&agent, json!(many)).await.unwrap_err().contains("choose what matters most"));
}

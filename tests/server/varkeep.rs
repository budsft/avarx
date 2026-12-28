use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{Agent, Client};

const VARKEEP: &str = "/api/projects/boat/varkeep";

async fn with_project() -> (Client, Agent) {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let agent = vera.agent().await;
    (vera, agent)
}

async fn keep(agent: &Agent, tasks: Value) -> Result<String, String> {
    agent.try_call("varkeep_write", json!({ "project": "boat", "tasks": tasks })).await
}

async fn update(agent: &Agent, number: i64, state: &str, note: Option<&str>) -> Result<String, String> {
    let news = json!({ "project": "boat", "number": number, "state": state, "note": note });
    agent.try_call("varkeep_update", news).await
}

fn numbers(list: &Value) -> Vec<(i64, &str)> {
    let list = list.as_array().unwrap().iter();
    list.map(|one| (one["number"].as_i64().unwrap(), one["state"].as_str().unwrap())).collect()
}

#[tokio::test]
async fn an_ai_puts_tasks_down_and_takes_one_up_when_asked() {
    let (mut vera, agent) = with_project().await;
    let night = json!({ "title": "Count night riders.", "text": "Mona needs it for the timetable." });
    let saved = keep(&agent, json!([night, { "title": "Show delays" }])).await.unwrap();
    for part in
        ["- task 1: Count night riders", "http://avarx.test/boat/varkeep", "do task 1", "Do not begin"]
    {
        assert!(saved.contains(part), "{part}: {saved}");
    }
    let list = vera.get(VARKEEP).await.ok().json;
    assert_eq!(numbers(&list), [(2, "open"), (1, "open")]);
    assert_eq!((&list[1]["title"], &list[1]["via"]), (&json!("Count night riders"), &json!("Claude")));
    let latest = vera.get("/api/activity?project=boat").await.ok().json;
    assert_eq!((&latest[0]["action"], &latest[0]["count"]), (&json!("added-task"), &json!(2)));

    // Whoever begins here hears of it, and that they have to be asked.
    let start = agent.call("start", json!({ "project": "boat" })).await;
    assert!(
        start.contains("when you are asked to") && start.contains("- task 2: Show delays"),
        "{start}"
    );
    let read = agent.call("varkeep_read", json!({ "project": "boat", "number": 1 })).await;
    for part in ["# Task 1: Count", "by Claude", "Mona needs it", "plan it here with the person"] {
        assert!(read.contains(part), "{part}: {read}");
    }

    update(&agent, 1, "doing", None).await.unwrap();
    assert_eq!(numbers(&vera.get(VARKEEP).await.ok().json), [(1, "doing"), (2, "open")]);
    let read = agent.call("varkeep_read", json!({ "project": "boat", "number": 1 })).await;
    assert!(read.contains("Claude began with it") && read.contains("ask the person"), "{read}");
    assert!(update(&agent, 1, "done", Some(" ")).await.unwrap_err().contains("`note` of task 1"));
    assert!(update(&agent, 1, "open", None).await.unwrap_err().contains("in the way"));
    update(&agent, 1, "done", Some("Counted in `src/night.rs`.")).await.unwrap();
    let list = vera.get(VARKEEP).await.ok().json;
    assert_eq!(numbers(&list), [(2, "open"), (1, "done")]);
    assert_eq!(list[1]["updatedBy"], json!(["vera", "Claude"]));
    assert_eq!(vera.get("/api/activity?project=boat").await.ok().json[0]["action"], "finished-task");
    assert!(!agent.call("start", json!({ "project": "boat" })).await.contains("task 1"));
    assert!(update(&agent, 9, "doing", None).await.unwrap_err().contains("no task 9"));
}

#[tokio::test]
async fn a_task_stays_short_and_is_not_put_down_twice() {
    let (mut vera, agent) = with_project().await;
    keep(&agent, json!([{ "title": "Show delays" }])).await.unwrap();
    // All of them or none.
    let twice = json!([{ "title": "Count night riders" }, { "title": "show delays" }]);
    assert!(keep(&agent, twice).await.unwrap_err().contains("task 1"));
    let plan = json!([{ "title": "Go offline", "text": "- [ ] Another step\n".repeat(100) }]);
    assert!(keep(&agent, plan).await.unwrap_err().contains("not a plan"));
    assert!(keep(&agent, json!([])).await.is_err());
    assert_eq!(numbers(&vera.get(VARKEEP).await.ok().json), [(1, "open")]);

    // Once it is done, it may come up again.
    update(&agent, 1, "done", Some("Shown.")).await.unwrap();
    keep(&agent, json!([{ "title": "Show delays" }])).await.unwrap();
    assert_eq!(numbers(&vera.get(VARKEEP).await.ok().json), [(2, "open"), (1, "done")]);
}

#[tokio::test]
async fn an_ai_leaves_alone_what_a_person_has_written() {
    let (mut vera, agent) = with_project().await;
    keep(&agent, json!([{ "title": "Show delays" }])).await.unwrap();
    let anew = json!([{ "number": 1, "title": "Show delays", "text": "On every stop." }]);
    keep(&agent, anew.clone()).await.unwrap();
    let task = vera.get(VARKEEP).await.ok().json[0].clone();
    assert_eq!(task["body"], "On every stop.");

    // A person changes it, and only what they have seen.
    let one = format!("{VARKEEP}/1");
    let mut text = json!({ "title": "Show delays", "body": "Only on the big stops.", "writtenAt": 1 });
    assert_eq!(vera.put(&one, text.clone()).await.status, StatusCode::CONFLICT);
    text["writtenAt"] = task["writtenAt"].clone();
    vera.put(&one, text).await.ok();
    assert!(keep(&agent, anew).await.unwrap_err().contains("a person has written task 1"));
    update(&agent, 1, "open", Some("The feed is missing.")).await.unwrap();
    let task = &vera.get(VARKEEP).await.ok().json[0];
    assert_eq!(
        (&task["body"], &task["note"], &task["via"]),
        (&json!("Only on the big stops."), &json!("The feed is missing."), &json!(""))
    );
}

#[tokio::test]
async fn people_keep_tasks_themselves_and_see_those_of_all_projects() {
    let (mut vera, agent) = with_project().await;
    vera.post("/api/projects", json!({ "name": "Car" })).await.ok();
    let mut noah = vera.with_person("noah", Role::Viewer).await;
    let task = |title: &str| json!({ "title": title, "body": "", "writtenAt": null });
    vera.post(VARKEEP, task("One")).await.ok();
    vera.post(VARKEEP, task("Two")).await.ok();
    vera.post("/api/projects/car/varkeep", task("Paint it")).await.ok();
    assert_eq!(noah.post(VARKEEP, task("Three")).await.status, StatusCode::FORBIDDEN);

    let one = format!("{VARKEEP}/1");
    let doing = json!({ "state": "doing", "note": null });
    assert_eq!(noah.put(&format!("{one}/state"), doing.clone()).await.status, StatusCode::FORBIDDEN);
    vera.put(&format!("{one}/state"), doing).await.ok();
    vera.put(&format!("{VARKEEP}/2/state"), json!({ "state": "done", "note": null })).await.ok();
    let open = noah.get("/api/varkeep").await.ok().json;
    assert_eq!(
        open,
        json!([
            { "project": ["boat", "Boat"], "number": 1, "title": "One", "state": "doing" },
            { "project": ["car", "Car"], "number": 1, "title": "Paint it", "state": "open" },
        ])
    );

    assert_eq!(noah.delete(&one).await.status, StatusCode::FORBIDDEN);
    vera.delete(&one).await.ok();
    assert_eq!(vera.delete(&one).await.status, StatusCode::NOT_FOUND);
    // Its number stays empty.
    keep(&agent, json!([{ "title": "One" }])).await.unwrap();
    assert_eq!(numbers(&vera.get(VARKEEP).await.ok().json), [(3, "open"), (2, "done")]);

    let reader = json!({ "name": "Reader", "access": "read", "sensitive": false });
    let reader = vera.agent_with(reader).await;
    assert!(keep(&reader, json!([{ "title": "More" }])).await.unwrap_err().contains("reading"));
}

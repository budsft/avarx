use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{Agent, Client};

fn routine(name: &str, projects: Value) -> Value {
    json!({
        "name": name, "body": "Look for open alerts.", "every": "day", "enabled": true,
        "projects": projects, "updatedAt": null,
    })
}

async fn with_projects() -> (Client, Agent) {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    for name in ["Boat", "Tram", "Ferry"] {
        let folder = format!("/code/{}", name.to_lowercase());
        agent.call("start", json!({ "folder": folder, "create": true, "name": name })).await;
    }
    (vera, agent)
}

fn run_of(text: &str) -> i64 {
    text.split("Run ").nth(1).unwrap().split(',').next().unwrap().parse().unwrap()
}

#[tokio::test]
async fn an_ai_makes_the_round_and_a_person_reads_what_came_out() {
    let (mut vera, agent) = with_projects().await;
    let slug = vera.post("/api/routines", routine("Security alerts", json!(null))).await.ok().json;
    assert_eq!(slug, "security-alerts");
    let start = agent.call("start", json!({ "project": "boat" })).await;
    assert!(start.contains("Security alerts, every day, never run. DUE"), "{start}");

    let round = agent.call("routine_start", json!({ "routine": "Security alerts" })).await;
    assert!(
        round.contains("Look for open alerts.") && round.contains("`tram`, Tram: /code/tram"),
        "{round}"
    );
    let run = run_of(&round);
    let report = |project: &str, state: &str, summary: &str| {
        json!({ "run": run, "results": [{
            "project": project, "state": state, "summary": summary,
            "links": [{ "title": "Pull request", "url": "https://github.com/my-org/boat/pull/1" }],
        }] })
    };
    let left = agent.call("routine_report", report("boat", "fine", "No open alerts.")).await;
    assert!(!left.contains("`boat`") && left.contains("`tram`") && left.contains("`ferry`"), "{left}");
    assert!(agent.try_call("routine_report", report("raft", "fine", "Ok.")).await.is_err());
    assert!(agent.try_call("routine_report", report("tram", "waiting", "Ok.")).await.is_err());

    // Broken off here. The next one goes on with what is left.
    let again = agent.call("routine_start", json!({ "routine": "security-alerts" })).await;
    assert_eq!(run_of(&again), run);
    assert!(again.contains("broken off") && !again.contains("`boat`"), "{again}");
    agent.call("routine_report", report("tram", "attention", "Raise Next.js to 17?")).await;
    let done = agent.call("routine_report", report("ferry", "skipped", "No repository.")).await;
    assert!(done.contains("http://avarx.test/reports"), "{done}");

    let reports = vera.get("/api/reports").await.ok().json;
    assert_eq!(reports[0]["routine"]["isDue"], false);
    assert!(reports[0]["runs"][0]["finishedAt"].is_i64(), "{reports}");
    let states: Vec<_> =
        reports[0]["results"].as_array().unwrap().iter().map(|result| &result["state"]).collect();
    assert_eq!(states, ["fine", "skipped", "attention"]);

    // It waits for the person, until they have dealt with it or a later run says otherwise.
    let waiting = vera.get("/api/waiting").await.ok().json;
    assert_eq!(waiting["attention"][0]["result"]["summary"], "Raise Next.js to 17?");
    assert_eq!(waiting["attention"][0]["routine"], json!(["security-alerts", "Security alerts"]));
    let settle = format!("/api/results/{}/settle", waiting["attention"][0]["result"]["id"]);
    vera.post(&settle, json!({ "settled": true })).await.ok();
    assert_eq!(vera.get("/api/waiting").await.ok().json["attention"], json!([]));
    vera.post(&settle, json!({ "settled": false })).await.ok();
    let next = agent.call("routine_start", json!({ "routine": "security-alerts" })).await;
    assert!(next.contains("attention: Raise Next.js to 17?"), "{next}");
    let report = json!({ "run": run_of(&next), "results": [{ "project": "tram", "state": "fixed", "summary": "Raised." }] });
    agent.call("routine_report", report).await;
    assert_eq!(vera.get("/api/waiting").await.ok().json["attention"], json!([]));
}

#[tokio::test]
async fn only_people_write_routines_and_choose_the_projects() {
    let (mut vera, agent) = with_projects().await;
    let mut noah = vera.with_person("noah", Role::Viewer).await;
    let some = routine("Tidy up", json!(["boat", "ferry"]));
    assert_eq!(noah.post("/api/routines", some.clone()).await.status, StatusCode::FORBIDDEN);
    vera.post("/api/routines", some).await.ok();
    assert_eq!(
        vera.post("/api/routines", routine("X", json!([]))).await.status,
        StatusCode::BAD_REQUEST
    );
    let round = agent.call("routine_start", json!({ "routine": "Tidy up" })).await;
    assert!(round.contains("`boat`") && !round.contains("`tram`"), "{round}");

    let new = json!({ "target": "routine", "title": "Failing checks", "every": "week", "body": "Read the log.", "reason": "You look at them by hand." });
    agent.call("suggest", new).await;
    let edits = json!([{ "old": "open alerts", "new": "open alerts and pull requests" }]);
    let change = json!({ "target": "routine", "which": "tidy-up", "edits": edits, "reason": "They belong together." });
    agent.call("suggest", change).await;
    for suggestion in vera.get("/api/suggestions").await.ok().json.as_array().unwrap() {
        let accept = format!("/api/suggestions/{}/accept", suggestion["id"]);
        vera.post(&accept, json!({ "body": suggestion["body"] })).await.ok();
    }
    let added = vera.get("/api/routines/failing-checks").await.ok().json;
    assert_eq!((&added["every"], &added["projects"]), (&json!("week"), &json!(null)));
    let mut changed = vera.get("/api/routines/tidy-up").await.ok().json;
    assert_eq!(changed["body"], "Look for open alerts and pull requests.");
    assert_eq!(changed["projects"], json!(["boat", "ferry"]));

    changed["name"] = json!("Clean up");
    changed["enabled"] = json!(false);
    vera.put("/api/routines/tidy-up", changed.clone()).await.ok();
    assert_eq!(vera.put("/api/routines/tidy-up", changed).await.status, StatusCode::CONFLICT);
    let list = agent.call("routine_start", json!({})).await;
    assert!(list.contains("`tidy-up`: Clean up") && list.contains("Switched off."), "{list}");
    vera.delete("/api/routines/tidy-up").await.ok();
    assert_eq!(vera.get("/api/reports").await.ok().json.as_array().unwrap().len(), 1);
}

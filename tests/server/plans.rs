use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::Client;

const PLANS: &str = "/api/projects/boat/plans";

/// A plan with three steps, and the numbers of these.
async fn planned(vera: &mut Client) -> (String, Vec<i64>) {
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let body =
        "Riders lose their place.\n\n- [ ] Keep the last stop\n- [ ] Offer it again\n- [ ] Test it";
    let id = vera
        .post(PLANS, json!({ "title": "Remember the stop", "body": body, "draft": true }))
        .await
        .ok()
        .json;
    let address = format!("{PLANS}/{id}");
    let steps = steps(&vera.get(&address).await.ok().json);
    (address, steps)
}

fn steps(plan: &Value) -> Vec<i64> {
    plan["steps"].as_array().unwrap().iter().map(|step| step["id"].as_i64().unwrap()).collect()
}

fn states(plan: &Value) -> Vec<&str> {
    plan["steps"].as_array().unwrap().iter().map(|step| step["state"].as_str().unwrap()).collect()
}

/// What a person does with a plan they have read.
async fn make_ready(vera: &mut Client, address: &str) {
    let seen = vera.get(address).await.ok().json["updatedAt"].clone();
    vera.put(&format!("{address}/state"), json!({ "state": "ready", "updatedAt": seen })).await.ok();
}

#[tokio::test]
async fn an_ai_works_through_a_plan_and_the_person_sees_it() {
    let mut vera = Client::signed_in().await;
    let (address, steps) = planned(&mut vera).await;
    let id: i64 = address.rsplit('/').next().unwrap().parse().unwrap();
    let agent = vera.agent().await;
    make_ready(&mut vera, &address).await;

    let start = agent.call("start", json!({ "project": "boat" })).await;
    assert!(start.contains(&format!("plan {id}, ready, 0 of 3 steps done")), "{start}");
    let text = agent.call("plan_read", json!({ "project": "boat" })).await;
    assert!(text.contains(&format!("- [ ] Keep the last stop ⟦{} todo⟧", steps[0])), "{text}");

    let update = |news: Value| json!({ "project": "boat", "plan": id, "steps": news });
    let begun = agent.call("plan_update", update(json!([{ "step": steps[0], "state": "doing" }]))).await;
    assert!(begun.contains("0 of 3"), "{begun}");
    let card = &vera.get(PLANS).await.ok().json[0];
    assert_eq!((&card["state"], &card["doing"]), (&json!("doing"), &json!("Keep the last stop")));

    let silent = json!([{ "step": steps[1], "state": "blocked" }]);
    assert!(agent.try_call("plan_update", update(silent)).await.unwrap_err().contains("in the way"));
    let news = json!([
        { "step": steps[0], "state": "done" },
        { "step": steps[1], "state": "blocked", "note": "The design is missing." },
    ]);
    let told = agent.call("plan_update", update(news)).await;
    assert!(told.contains("1 of 3") && told.contains("Test it"), "{told}");
    let waiting = vera.get("/api/waiting").await.ok().json;
    assert_eq!(waiting["blocked"][0]["note"], "The design is missing.");
    let early = json!({ "project": "boat", "plan": id, "finished": true });
    assert!(agent.try_call("plan_update", early).await.unwrap_err().contains("not done"));

    // The person clears the way and ticks one off themselves.
    vera.post(&format!("{address}/progress"), json!({ "step": [steps[1], "done"] })).await.ok();
    let plan = vera.get(&address).await.ok().json;
    assert_eq!((&plan["steps"][1]["note"], &plan["steps"][1]["via"]), (&json!(""), &json!("")));
    let last = json!([{ "step": steps[2], "state": "done" }]);
    assert!(agent.call("plan_update", update(last)).await.contains("is done"));
    let plan = vera.get(&address).await.ok().json;
    assert_eq!((&plan["state"], plan["finishedAt"].is_i64()), (&json!("done"), true));
    let latest = vera.get("/api/activity?project=boat").await.ok().json;
    assert_eq!(latest[0]["action"], "finished-plan");
}

#[tokio::test]
async fn changing_the_text_keeps_the_progress_and_new_steps_open_the_plan_again() {
    let mut vera = Client::signed_in().await;
    let (address, old) = planned(&mut vera).await;
    for step in &old {
        vera.post(&format!("{address}/progress"), json!({ "step": [step, "done"] })).await.ok();
    }
    let plan = vera.get(&address).await.ok().json;
    assert_eq!(plan["state"], "done");

    let body =
        "- [ ] Ask riders\n- [ ] Keep the last stop\n- [ ] Offer it again gently\n- [x] Told Mona";
    let mut text = json!({ "title": "Remember the stop", "body": body, "updatedAt": 1 });
    assert_eq!(vera.put(&address, text.clone()).await.status, StatusCode::CONFLICT);
    text["updatedAt"] = plan["updatedAt"].clone();
    vera.put(&address, text).await.ok();
    let plan = vera.get(&address).await.ok().json;
    assert_eq!(states(&plan), ["todo", "done", "done", "done"]);
    assert_eq!(steps(&plan)[1..3], old[..2]);
    assert_eq!((&plan["state"], &plan["finishedAt"]), (&json!("doing"), &Value::Null));
    assert!(!plan["body"].as_str().unwrap().contains("[x]"));
}

#[tokio::test]
async fn an_ai_only_suggests_changes_to_the_plan_of_a_person() {
    let mut vera = Client::signed_in().await;
    let (address, _) = planned(&mut vera).await;
    let agent = vera.agent().await;
    let id = address.rsplit('/').next().unwrap();
    // A draft is not begun by itself, so it has to be asked for.
    let list = agent.call("plan_read", json!({ "project": "boat" })).await;
    assert!(list.contains(&format!("plan {id}, draft")) && !list.contains("⟦"), "{list}");
    let number: i64 = id.parse().unwrap();
    let told = agent.call("plan_read", json!({ "project": "boat", "plan": number })).await;
    let line = told.lines().find(|line| line.contains("Test it")).unwrap();
    // It quotes the line with the state behind it, as it was read.
    let edits = json!([{ "old": line, "new": format!("{line}\n- [ ] Tell the riders") }]);
    let idea = json!({ "target": "plan", "project": "boat", "which": id, "edits": edits, "reason": "They ask." });
    let answer = agent.call("suggest", idea).await;
    assert!(answer.contains("http://avarx.test/suggestions"), "{answer}");
    assert_eq!(states(&vera.get(&address).await.json).len(), 3);

    let open = vera.get("/api/suggestions").await.ok().json;
    assert_eq!((&open[0]["which"], &open[0]["title"]), (&json!(id), &json!("Remember the stop")));
    assert_eq!(open[0]["isOld"], false);
    let accept = format!("/api/suggestions/{}/accept", open[0]["id"]);
    vera.post(&accept, json!({ "body": open[0]["body"] })).await.ok();
    let plan = vera.get(&address).await.ok().json;
    assert_eq!(plan["steps"][3]["text"], "Tell the riders");
    assert_eq!(vera.post(&accept, json!({ "body": "" })).await.status, StatusCode::NOT_FOUND);

    let new = json!({ "target": "plan", "project": "boat", "title": "Night boats", "body": "- [ ] Count them", "reason": "You asked." });
    agent.call("suggest", new).await;
    let open = vera.get("/api/suggestions").await.ok().json;
    vera.post(&format!("/api/suggestions/{}/accept", open[0]["id"]), json!({ "body": open[0]["body"] }))
        .await
        .ok();
    let plans = vera.get(PLANS).await.ok().json;
    assert_eq!((plans.as_array().unwrap().len(), &plans[0]["state"]), (2, &json!("ready")));
}

#[tokio::test]
async fn an_ai_drafts_plans_and_nobody_begins_before_a_person_agrees() {
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let agent = vera.agent().await;
    let write = |plans: Value| json!({ "project": "boat", "plans": plans });
    let night =
        json!({ "title": "Count night riders", "text": "Nobody knows.\n\n- [x] Ask\n- [ ] Count" });

    // All of them or none.
    let vague = json!([night, { "title": "Be faster", "text": "- Somehow" }]);
    assert!(agent.try_call("plan_write", write(vague)).await.unwrap_err().contains("no steps"));
    assert_eq!(vera.get(PLANS).await.ok().json, json!([]));

    let both = json!([night, { "title": "Show delays", "text": "- [ ] Read the feed" }]);
    let told = agent.call("plan_write", write(both)).await;
    assert!(
        told.contains("Count night riders") && told.contains("http://avarx.test/boat/plans/"),
        "{told}"
    );
    let plans = vera.get(PLANS).await.ok().json;
    let id = |title: &str| {
        let plan = plans.as_array().unwrap().iter().find(|plan| plan["title"] == title).unwrap();
        assert_eq!((&plan["state"], &plan["draftedVia"]), (&json!("draft"), &json!("Claude")));
        plan["id"].as_i64().unwrap()
    };
    let (night, delays) = (id("Count night riders"), id("Show delays"));

    // It tells no AI what to do, and none can start it, not even with a note.
    let start = agent.call("start", json!({ "project": "boat" })).await;
    assert!(start.contains(&format!("plan {night}, draft by an AI")), "{start}");
    let read = agent.call("plan_read", json!({ "project": "boat", "plan": night })).await;
    assert!(read.contains("no person has said yet"), "{read}");
    let address = format!("{PLANS}/{night}");
    let step = steps(&vera.get(&address).await.ok().json)[1];
    for news in [
        json!({ "project": "boat", "plan": night, "steps": [{ "step": step, "state": "doing" }] }),
        json!({ "project": "boat", "plan": night, "note": "I begin." }),
    ] {
        assert!(agent.try_call("plan_update", news).await.unwrap_err().contains("ready"));
    }
    assert_eq!(vera.get(&address).await.ok().json["state"], "draft");

    // What the person agrees to is what they have read.
    let seen = vera.get(&address).await.ok().json["updatedAt"].clone();
    let anew = json!([{ "plan": night, "title": "Count night riders", "text": "- [ ] Count twice" }]);
    agent.call("plan_write", write(anew.clone())).await;
    let ready = json!({ "state": "ready", "updatedAt": seen });
    assert_eq!(vera.put(&format!("{address}/state"), ready).await.status, StatusCode::CONFLICT);
    make_ready(&mut vera, &address).await;
    let plan = vera.get(&address).await.ok().json;
    assert_eq!((&plan["body"], &plan["draftedVia"]), (&json!("- [ ] Count twice"), &json!("")));
    let step = steps(&plan)[0];
    let begin =
        json!({ "project": "boat", "plan": night, "steps": [{ "step": step, "state": "doing" }] });
    agent.call("plan_update", begin).await;

    // From then on, and from the first word a person changes, it is theirs.
    assert!(agent.try_call("plan_write", write(anew)).await.unwrap_err().contains("suggest"));
    let address = format!("{PLANS}/{delays}");
    let seen = vera.get(&address).await.ok().json["updatedAt"].clone();
    let text = json!({ "title": "Show delays", "body": "- [ ] Ask for the feed", "updatedAt": seen });
    vera.put(&address, text).await.ok();
    let late = json!([{ "plan": delays, "title": "Show delays", "text": "- [ ] Guess" }]);
    assert!(agent.try_call("plan_write", write(late)).await.unwrap_err().contains("suggest"));

    let reader = json!({ "name": "Reader", "access": "read", "sensitive": false });
    let reader = vera.agent_with(reader).await;
    let more = json!([{ "title": "More", "text": "- [ ] More" }]);
    assert!(reader.try_call("plan_write", write(more)).await.unwrap_err().contains("reading"));
}

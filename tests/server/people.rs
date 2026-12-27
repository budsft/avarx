use std::time::Duration;

use avarx::{auth::Role, clock::DAY};
use axum::{body::Body, http::StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::support::{Client, PASSWORD};

/// Makes an invitation and gives the secret of its link.
async fn invite(owner: &mut Client, role: &str) -> String {
    let made = owner.post("/api/people/invitations", json!({ "role": role, "note": "" })).await.ok();
    let link = made.json["link"].as_str().unwrap().to_owned();
    link.strip_prefix("http://avarx.test/join#").unwrap().to_owned()
}

fn acceptance(secret: &str, username: &str) -> Value {
    json!({ "secret": secret, "username": username, "password": PASSWORD })
}

async fn join(client: &Client, secret: &str, username: &str) -> Client {
    let mut guest = client.stranger();
    guest.post("/api/invitation/accept", acceptance(secret, username)).await.ok();
    guest
}

/// The number of somebody, by their name.
async fn id_of(client: &mut Client, username: &str) -> i64 {
    let people = client.get("/api/people").await.ok().json;
    let members = people["members"].as_array().unwrap();
    members.iter().find(|member| member["username"] == username).unwrap()["id"].as_i64().unwrap()
}

#[tokio::test]
async fn a_link_lets_one_person_in() {
    let mut vera = Client::signed_in().await;
    let request = json!({ "role": "editor", "note": " Mona, for the boat " });
    let made = vera.post("/api/people/invitations", request).await.ok().json;
    let secret = made["link"].as_str().unwrap().split_once('#').unwrap().1.to_owned();
    let open = vera.get("/api/people").await.ok();
    assert!(!open.text().contains(&secret));
    assert_eq!(open.json["invitations"][0]["note"], "Mona, for the boat");
    assert_eq!(open.json["invitations"][0]["expiresAt"], made["expiresAt"]);

    let mut mona = vera.stranger();
    let offer = mona.post("/api/invitation", json!({ "secret": secret })).await.ok().json;
    assert_eq!(offer["workspace"], "vera");
    assert_eq!(offer["invitedBy"], "vera");
    assert_eq!(offer["role"], "editor");
    mona.post("/api/invitation/accept", acceptance(&secret, " mona ")).await.ok();
    let account = mona.get("/api/bootstrap").await.json["account"].take();
    assert_eq!(
        account,
        json!({ "state": "signed-in", "username": "mona", "role": "editor", "workspace": "vera" })
    );
    let news = vera.get("/api/activity").await.ok().json;
    assert_eq!((&news[0]["who"], &news[0]["action"]), (&json!("mona"), &json!("joined")));

    // Once, and by nobody else.
    let mut eve = vera.stranger();
    let again = eve.post("/api/invitation/accept", acceptance(&secret, "eve")).await;
    assert_eq!(again.json["error"]["code"], "no_invitation");
    let people = vera.get("/api/people").await.ok().json;
    assert_eq!(people["members"].as_array().unwrap().len(), 2);
    assert_eq!(people["invitations"], json!([]));
}

#[tokio::test]
async fn a_link_ends_after_a_week_or_when_it_is_taken_back() {
    let mut vera = Client::signed_in().await;
    let (old, unwanted) = (invite(&mut vera, "editor").await, invite(&mut vera, "editor").await);
    let open = vera.get("/api/people").await.ok().json["invitations"].take();
    let number = |index: usize| open[index]["id"].as_i64().unwrap();
    vera.delete(&format!("/api/people/invitations/{}", number(0))).await.ok();
    let mut tx = vera.app.db.write().await.unwrap();
    sqlx::query("UPDATE invitations SET expires_at = expires_at - ?1 WHERE id = ?2")
        .bind(7 * DAY)
        .bind(number(1))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(vera.get("/api/people").await.ok().json["invitations"], json!([]));
    let mut guest = vera.stranger();
    for secret in [old, unwanted] {
        let offer = guest.post("/api/invitation", json!({ "secret": secret })).await;
        assert_eq!(offer.json["error"]["code"], "no_invitation");
        let accepted = guest.post("/api/invitation/accept", acceptance(&secret, "mona")).await;
        assert_eq!(accepted.json["error"]["code"], "no_invitation");
    }
}

#[tokio::test]
async fn a_refused_name_leaves_the_link_usable() {
    let mut vera = Client::signed_in().await;
    let secret = invite(&mut vera, "viewer").await;
    let mut guest = vera.stranger();
    let mut refused = async |username: &str, password: &str| {
        let input = json!({ "secret": secret, "username": username, "password": password });
        guest.post("/api/invitation/accept", input).await.json["error"]["code"].take()
    };
    assert_eq!(refused("VERA", "battery staple").await, "name_taken");
    assert_eq!(refused("mona", "short").await, "weak_password");
    assert_eq!(refused(" ", PASSWORD).await, "invalid_username");
    // An owner who tries their own link would otherwise become a viewer.
    assert_eq!(refused("vera", PASSWORD).await, "already_here");
    assert_eq!(vera.get("/api/bootstrap").await.json["account"]["role"], "owner");
    join(&vera, &secret, "mona").await.get("/api/projects").await.ok();
}

#[tokio::test]
async fn guessing_links_and_names_is_slowed_down() {
    let mut vera = Client::signed_in().await;
    let secret = invite(&mut vera, "viewer").await;
    let mut eve = vera.stranger();
    let guess = json!({ "secret": secret, "username": "vera", "password": "wrong horse!" });
    for _ in 0..3 {
        let missed = eve.post("/api/invitation/accept", guess.clone()).await;
        assert_eq!(missed.status, StatusCode::CONFLICT);
    }
    for _ in 0..2 {
        // A link that works says nothing about a password, so it forgives nothing.
        eve.post("/api/invitation", json!({ "secret": secret })).await.ok();
        let missed = eve.post("/api/invitation", json!({ "secret": "0".repeat(64) })).await;
        assert_eq!(missed.status, StatusCode::NOT_FOUND);
    }
    for path in ["/api/invitation", "/api/invitation/accept", "/api/login"] {
        assert_eq!(eve.post(path, guess.clone()).await.status, StatusCode::TOO_MANY_REQUESTS, "{path}");
    }
}

#[tokio::test]
async fn only_an_owner_at_the_browser_decides_who_is_here() {
    let mut vera = Client::signed_in().await;
    let editor = vera.with_person("mona", Role::Editor).await;
    let viewer = vera.with_person("igor", Role::Viewer).await;
    invite(&mut vera, "viewer").await;
    let open = vera.get("/api/people").await.ok().json["invitations"][0]["id"].take();
    let mona = id_of(&mut vera, "mona").await;
    for mut other in [editor, viewer] {
        // They see who is here, and nothing more.
        let people = other.get("/api/people").await.ok().json;
        assert_eq!(people["members"].as_array().unwrap().len(), 3);
        let request = json!({ "role": "owner", "note": "" });
        for refused in [
            other.post("/api/people/invitations", request).await,
            other.delete(&format!("/api/people/invitations/{open}")).await,
            other.put(&format!("/api/people/{mona}"), json!({ "role": "owner" })).await,
            other.delete(&format!("/api/people/{mona}")).await,
        ] {
            assert_eq!(refused.status, StatusCode::FORBIDDEN);
        }
    }
    // The token of an owner opens none of these addresses.
    let agent = vera.agent().await;
    let reply = agent.request(axum::http::Method::GET, "/api/people", None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    let people = vera.get("/api/people").await.ok().json;
    assert_eq!(people["invitations"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_workspace_always_keeps_an_owner() {
    let mut vera = Client::signed_in().await;
    let mut mona = vera.with_person("mona", Role::Editor).await;
    let (vera_id, mona_id) = (id_of(&mut vera, "vera").await, id_of(&mut vera, "mona").await);
    let as_role = |role: &str| json!({ "role": role });
    let demoted = vera.put(&format!("/api/people/{vera_id}"), as_role("editor")).await;
    assert_eq!(demoted.json["error"]["code"], "last_owner");
    assert_eq!(vera.delete(&format!("/api/people/{vera_id}")).await.json["error"]["code"], "last_owner");
    vera.get("/api/projects").await.ok();

    vera.put(&format!("/api/people/{mona_id}"), as_role("owner")).await.ok();
    vera.delete(&format!("/api/people/{vera_id}")).await.ok();
    assert_eq!(vera.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);
    // Without a workspace there is nothing to sign in to.
    let login = json!({ "username": "vera", "password": PASSWORD });
    assert_eq!(vera.post("/api/login", login).await.status, StatusCode::FORBIDDEN);
    let unknown = mona.put(&format!("/api/people/{vera_id}"), as_role("owner")).await;
    assert_eq!(unknown.json["error"]["code"], "unknown_person");
}

/// Reads until the connection ends, and gives what came over it.
async fn rest_of(stream: Body) -> String {
    let rest = timeout(Duration::from_secs(5), stream.collect()).await;
    let bytes = rest.expect("the connection is still open").unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn whoever_is_removed_is_out_at_once_and_for_good() {
    let mut vera = Client::signed_in().await;
    let secret = invite(&mut vera, "editor").await;
    let mut mona = join(&vera, &secret, "mona").await;
    let agent = mona.agent().await;
    let written = json!({ "folder": "/code/boat", "create": true, "name": "Boat" });
    agent.call("start", written).await;
    let command = agent.call("map_scan", json!({ "project": "boat" })).await;
    let scan = command.split("http://avarx.test").nth(1).unwrap().split_whitespace().next().unwrap();
    let (hers, others) = (mona.listen().await, vera.listen().await);

    let mona_id = id_of(&mut vera, "mona").await;
    vera.delete(&format!("/api/people/{mona_id}")).await.ok();
    rest_of(hers).await;
    let still_open = timeout(Duration::from_millis(200), others.collect()).await;
    assert!(still_open.is_err(), "the others keep listening");
    assert_eq!(mona.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);
    assert!(agent.try_call("start", json!({ "project": "boat" })).await.is_err());
    let sent = mona.post(scan, json!({ "files": [] })).await;
    assert_eq!(sent.json["error"]["code"], "used_address");
    // Her work stays, with her name on it.
    let news = vera.get("/api/activity").await.ok().json;
    assert_eq!((&news[0]["who"], &news[0]["action"]), (&json!("mona"), &json!("added-project")));

    // Back with the same account, and without what she had before.
    let secret = invite(&mut vera, "viewer").await;
    let mut back = join(&vera, &secret, "Mona").await;
    assert_eq!(id_of(&mut vera, "mona").await, mona_id);
    assert_eq!(back.get("/api/bootstrap").await.json["account"]["role"], "viewer");
    assert_eq!(back.get("/api/account/tokens").await.ok().json, json!([]));
    assert_eq!(mona.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);
    assert!(agent.try_call("start", json!({ "project": "boat" })).await.is_err());
}

#[tokio::test]
async fn an_owner_leaves_no_way_back_behind() {
    let mut vera = Client::signed_in().await;
    let mut mona = vera.with_person("mona", Role::Owner).await;
    let mona_id = id_of(&mut vera, "mona").await;
    let mut guest = vera.stranger();
    let (first, kept) = (invite(&mut mona, "owner").await, invite(&mut vera, "viewer").await);
    vera.put(&format!("/api/people/{mona_id}"), json!({ "role": "editor" })).await.ok();
    let offer = guest.post("/api/invitation", json!({ "secret": first })).await;
    assert_eq!(offer.status, StatusCode::NOT_FOUND);

    vera.put(&format!("/api/people/{mona_id}"), json!({ "role": "owner" })).await.ok();
    let second = invite(&mut mona, "owner").await;
    vera.delete(&format!("/api/people/{mona_id}")).await.ok();
    let offer = guest.post("/api/invitation", json!({ "secret": second })).await;
    assert_eq!(offer.status, StatusCode::NOT_FOUND);
    guest.post("/api/invitation", json!({ "secret": kept })).await.ok();
}

#[tokio::test]
async fn a_signed_out_device_stops_listening() {
    let mut laptop = Client::signed_in().await;
    let phone = laptop.sign_in("vera").await;
    let (on_laptop, on_phone) = (laptop.listen().await, phone.listen().await);
    laptop.send(axum::http::Method::DELETE, "/api/account/devices", None).await.ok();
    rest_of(on_phone).await;
    laptop.post("/api/logout", json!({})).await.ok();
    rest_of(on_laptop).await;
}

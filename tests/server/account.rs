use avarx::auth::Role;
use axum::http::StatusCode;
use serde_json::json;

use crate::support::{Client, PASSWORD, SETUP_CODE};

#[tokio::test]
async fn setup_login_and_logout() {
    let mut client = Client::start().await;
    assert_eq!(client.get("/api/bootstrap").await.json["account"]["state"], "setup");
    assert_eq!(client.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);

    let wrong = json!({ "code": "NOPE-NOPE", "username": "vera", "password": PASSWORD });
    assert_eq!(client.post("/api/setup", wrong).await.status, StatusCode::FORBIDDEN);
    let weak = json!({ "code": SETUP_CODE, "username": "vera", "password": "short" });
    assert_eq!(client.post("/api/setup", weak).await.json["error"]["code"], "weak_password");

    client.sign_up().await;
    let page = client.get("/api/bootstrap").await.json;
    assert_eq!(
        page["account"],
        json!({ "state": "signed-in", "username": "vera", "role": "owner", "workspace": "vera" })
    );
    assert_eq!(page["look"], json!({ "theme": "default", "mode": "system", "ambience": true }));

    client.post("/api/logout", json!({})).await.ok();
    assert_eq!(client.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(client.get("/api/bootstrap").await.json["account"]["state"], "signed-out");

    let bad = json!({ "username": "vera", "password": "wrong horse!" });
    assert_eq!(client.post("/api/login", bad).await.json["error"]["code"], "wrong_credentials");
    client.post("/api/login", json!({ "username": "vera", "password": PASSWORD })).await.ok();
    client.get("/api/projects").await.ok();
}

#[tokio::test]
async fn guessing_passwords_is_slowed_down() {
    let mut client = Client::signed_in().await;
    client.post("/api/logout", json!({})).await;
    let guess = || json!({ "username": "vera", "password": "wrong horse!" });
    for _ in 0..5 {
        assert_eq!(client.post("/api/login", guess()).await.status, StatusCode::BAD_REQUEST);
    }
    let blocked = client.post("/api/login", guess()).await;
    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(blocked.headers.contains_key("retry-after"));
}

#[tokio::test]
async fn devices_can_be_listed_and_signed_out() {
    let mut laptop = Client::signed_in().await;
    let mut phone = laptop.sign_in("vera").await;
    let devices = laptop.get("/api/account/devices").await.ok().json;
    assert_eq!(devices.as_array().unwrap().len(), 2);
    let other = devices.as_array().unwrap().iter().find(|device| device["current"] == false).unwrap();
    laptop.delete(&format!("/api/account/devices/{}", other["id"])).await.ok();
    assert_eq!(phone.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);

    let mut tablet = laptop.sign_in("vera").await;
    let change = json!({ "current": PASSWORD, "new": "battery staple" });
    laptop.post("/api/account/password", change).await.ok();
    assert_eq!(tablet.get("/api/projects").await.status, StatusCode::UNAUTHORIZED);
    laptop.get("/api/projects").await.ok();
}

#[tokio::test]
async fn a_look_belongs_to_a_person() {
    let mut vera = Client::signed_in().await;
    let mut mona = vera.with_person("mona", Role::Viewer).await;
    let atlas = json!({ "theme": "atlas", "mode": "dark", "ambience": false });
    mona.put("/api/account/look", atlas.clone()).await.ok();
    assert_eq!(mona.get("/api/account/look").await.json, atlas);
    assert_eq!(vera.get("/api/account/look").await.json["theme"], "default");
    let unknown = json!({ "theme": "disco", "mode": "dark" });
    assert_eq!(mona.put("/api/account/look", unknown).await.status, StatusCode::BAD_REQUEST);
}

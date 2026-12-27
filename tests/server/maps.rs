use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::{Agent, Client};

/// Sends a scan the way the `avarx scan` program does.
async fn scan(agent: &Agent, project: &str, files: Value) -> String {
    let command = agent.call("map_scan", json!({ "project": project })).await;
    let address =
        command.split("--to http://avarx.test").nth(1).unwrap().split_whitespace().next().unwrap();
    let reply = post_scan(agent, address, &files).await.ok().text();
    assert_eq!(post_scan(agent, address, &files).await.status, StatusCode::NOT_FOUND, "it works once");
    reply
}

async fn post_scan(agent: &Agent, address: &str, files: &Value) -> crate::support::Reply {
    use axum::{body::Body, http::Request};
    // Without a token: the address is the secret.
    let request = Request::builder()
        .method(Method::POST)
        .uri(address)
        .header("host", "avarx.test")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "commit": "abc123", "files": files }).to_string()))
        .unwrap();
    crate::support::send(&agent.router, request).await
}

#[tokio::test]
async fn on_the_same_computer_the_server_is_the_scanner() {
    use axum::{body::Body, http::Request};
    let mut vera = Client::signed_in().await;
    vera.post("/api/projects", json!({ "name": "Boat" })).await.ok();
    let agent = vera.agent().await;
    let command = async |host: &str| {
        let request = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/tools/map_scan")
            .header("host", host)
            .header("authorization", format!("Bearer {}", agent.secret))
            .body(Body::from(json!({ "project": "boat" }).to_string()))
            .unwrap();
        let text = crate::support::send(&agent.router, request).await.ok().text();
        text.lines().find(|line| line.starts_with("  ")).unwrap().trim().to_owned()
    };
    let here = std::env::current_exe().unwrap();
    let expected = format!("{} scan --to http://localhost:8900/scan/", here.display());
    assert!(command("localhost:8900").await.starts_with(&expected));
    // From anywhere else, its path means nothing.
    assert!(command("avarx.test").await.starts_with("docker run --rm"));
}

fn file(path: &str, hash: &str, names: &[&str], links: Value) -> Value {
    let names: Vec<_> = names
        .iter()
        .map(|name| json!({ "name": name, "kind": "function", "line": 3, "lines": 9, "public": true }))
        .collect();
    json!({ "path": path, "language": "rust", "lines": 80, "hash": hash, "names": names, "links": links })
}

fn small_project() -> Value {
    json!([
        file(
            "src/main.rs",
            "1",
            &["main"],
            json!([{ "from": "main", "to": "src/api.rs#router", "kind": "uses" }])
        ),
        file(
            "src/api.rs",
            "2",
            &["router", "save"],
            json!([{ "from": "save", "to": "src/db.rs#Db::write", "kind": "uses" }])
        ),
        file("src/db.rs", "3", &["Db", "Db::write"], json!([])),
        file("web/app.ts", "4", &["save"], json!([{ "to": "web/gone.ts", "kind": "imports" }])),
    ])
}

async fn mapped() -> (Client, Agent) {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    agent.call("start", json!({ "folder": "/code/boat", "create": true })).await;
    let reply = scan(&agent, "boat", small_project()).await;
    // The link to a file that is not there is left out.
    assert!(reply.contains("4 files, 6 names and 2 links"), "{reply}");
    assert!(reply.contains("4 files are waiting"), "{reply}");
    (vera, agent)
}

fn description() -> Value {
    json!({
        "project": "boat",
        "regions": ["server | Server | Answers requests | and stores them.", "app | App | What people see."],
        "files": [
            "src/main.rs | server | Start | Starts the server.",
            "src/api.rs | server | Routes | Knows every address.",
            "src/db.rs | Server | Storage | Keeps everything in one file.",
            "app.ts | app | Form | Lets people write.",
        ],
        "names": ["src/db.rs#Db::write | Waits for its turn."],
        "outside": ["sqlite | database | SQLite | The file with all data."],
        "links": ["web/app.ts#save > src/api.rs#save | calls | POST /save", "src/db.rs > outside:sqlite | Writes!"],
    })
}

#[tokio::test]
async fn an_ai_maps_a_project() {
    let (mut vera, agent) = mapped().await;
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    // Before anybody says something, a folder is as good as a region.
    assert_eq!(map["regions"][0]["origin"], "folder");
    let work = agent.call("map_work", json!({ "project": "boat" })).await;
    assert!(work.contains("To describe: 4 files"), "{work}");
    assert!(work.contains("- api.rs (80 lines): function router, function save"), "{work}");
    assert!(work.contains("  uses src/db.rs") && work.contains("  used by src/main.rs"), "{work}");

    let saved = agent.call("map_write", description()).await;
    assert!(saved.contains("Saved: 2 regions, 4 files, 1 names, 1 outside things, 2 links."), "{saved}");
    assert!(saved.contains("Every file has a description"), "{saved}");

    let map = vera.get("/api/projects/boat/map").await.ok().json;
    let regions = map["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 2, "the folders are gone: {regions:?}");
    assert_eq!(regions[0]["summary"], "Answers requests | and stores them.");
    let places = map["places"].as_array().unwrap();
    let place = |key: &str| places.iter().find(|place| place["key"] == key).unwrap();
    assert_eq!(
        (&place("web/app.ts")["title"], &place("web/app.ts")["state"]),
        (&json!("Form"), &json!("described"))
    );
    assert_eq!(place("outside:sqlite")["region"], place("src/db.rs")["region"]);
    let calls = map["links"].as_array().unwrap().iter().find(|link| link[2] == "calls").unwrap();
    assert_eq!((&calls[3], &calls[4]), (&json!("POST /save"), &json!(true)));

    let cards = vera.get("/api/projects").await.ok().json;
    assert_eq!(
        (&cards[0]["files"], &cards[0]["described"], &cards[0]["stale"]),
        (&json!(4), &json!(4), &json!(0))
    );
    assert_eq!(cards[0]["sketch"].as_array().unwrap().len(), 4);
    let activity = vera.get("/api/activity").await.ok().json;
    assert_eq!(
        (&activity[0]["action"], &activity[0]["count"], &activity[0]["via"]),
        (&json!("described"), &json!(4), &json!("Claude"))
    );
}

#[tokio::test]
async fn a_second_scan_keeps_what_was_said() {
    let (mut vera, agent) = mapped().await;
    agent.call("map_write", description()).await;
    let before = vera.get("/api/projects/boat/map").await.ok().json;

    let mut files = small_project();
    files[0]["hash"] = json!("changed");
    files[2]["path"] = json!("src/storage.rs");
    files[1]["links"][0]["to"] = json!("src/storage.rs#Db::write");
    files.as_array_mut().unwrap().push(file("src/jobs.rs", "5", &["run"], json!([])));
    let reply = scan(&agent, "boat", files).await;
    assert!(reply.contains("Since the last scan: 1 new, 1 changed, 1 renamed."), "{reply}");
    assert!(reply.contains("2 files are waiting"), "{reply}");

    let map = vera.get("/api/projects/boat/map").await.ok().json;
    let find = |map: &Value, key: &str| {
        map["places"].as_array().unwrap().iter().find(|place| place["key"] == key).unwrap().clone()
    };
    let moved = find(&map, "src/storage.rs");
    assert_eq!((&moved["id"], &moved["title"]), (&find(&before, "src/db.rs")["id"], &json!("Storage")));
    // A new file is taken in by the region around it.
    assert_eq!(find(&map, "src/jobs.rs")["region"], moved["region"]);
    // What an AI linked is still there, and leads to the new path.
    assert!(
        map["links"]
            .as_array()
            .unwrap()
            .iter()
            .any(|link| link[2] == "writes" && link[0] == moved["id"])
    );

    let work = agent.call("map_work", json!({ "project": "boat" })).await;
    assert!(work.contains("changed since: server | Start | Starts the server."), "{work}");
    let input = json!({ "project": "boat", "files": ["src/main.rs | =", "src/jobs.rs | ="] });
    let saved = agent.call("map_write", input).await;
    assert!(saved.contains("Saved: 1 files.") && saved.contains("it has no description yet"), "{saved}");
}

#[tokio::test]
async fn a_region_waits_for_its_files() {
    let (mut vera, agent) = mapped().await;
    let regions = json!([
        "server | Server | Answers.",
        "app | App | What people see.",
        "spare | Spare | Nothing."
    ]);
    let first = json!({ "project": "boat", "regions": regions, "files": ["src/api.rs | server | Routes | Knows."] });
    agent.call("map_write", first).await;
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    let names: Vec<_> = map["regions"].as_array().unwrap().iter().map(|region| &region["key"]).collect();
    assert!(names.contains(&&json!("server")) && !names.contains(&&json!("app")), "{names:?}");

    let files = [
        "web/app.ts | app | Form | Lets people write.",
        "src/main.rs | server | Start | Starts.",
        "src/db.rs | server | Storage | Keeps.",
    ];
    let second = agent.call("map_write", json!({ "project": "boat", "files": files })).await;
    assert!(second.contains("Saved: 3 files."), "{second}");
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    let regions: Vec<_> =
        map["regions"].as_array().unwrap().iter().map(|region| &region["key"]).collect();
    assert_eq!(regions, ["server", "app"]);
    let refused = agent
        .call("map_write", json!({ "project": "boat", "files": ["src/db.rs | spare | A | B."] }))
        .await;
    assert!(
        refused.contains("there are: app, server") || refused.contains("there are: server, app"),
        "{refused}"
    );
}

#[tokio::test]
async fn an_ai_is_told_what_was_wrong() {
    let (_vera, agent) = mapped().await;
    let input = json!({
        "project": "boat",
        "regions": ["Server"],
        "files": ["src/other/api.rs | server | Routes | Knows.", "src/api.rs | nowhere | Routes | Knows.",
                  "src/db.rs | nowhere | Storage | Keeps.", "src/api.rs"],
        "links": ["src/api.rs#rooter > src/db.rs | calls", "src/api.rs > src/api.rs | calls"],
    });
    let reply = agent.call("map_write", input).await;
    for expected in [
        "Nothing was saved.",
        "Not saved: 7 lines.",
        "`src/api.rs | nowhere | Routes | Knows.` and 1 more",
        "there is src/api.rs",
        "there is no region \"nowhere\"",
        "it has router, save",
        "a link needs two different ends",
    ] {
        assert!(reply.contains(expected), "{expected} is not in {reply}");
    }
    let unknown =
        agent.try_call("map_read", json!({ "project": "boat", "about": "src/rooter.rs" })).await;
    assert!(unknown.unwrap_err().contains("there is no"));
}

#[tokio::test]
async fn an_ai_finds_its_way_by_the_map() {
    let (_vera, agent) = mapped().await;
    agent.call("map_write", description()).await;
    let overview = agent.call("map_read", json!({ "project": "boat" })).await;
    assert!(
        overview.contains("- server: Server, 4 files.") && overview.contains("outside:sqlite"),
        "{overview}"
    );
    // It must not sound as if nothing had changed in the code since.
    assert!(overview.contains("only another scan tells"), "{overview}");
    let about = agent.call("map_read", json!({ "project": "boat", "about": "src/api.rs" })).await;
    assert!(about.contains("- calls web/app.ts#save POST /save"), "{about}");
    assert!(about.contains("- uses src/db.rs#Db::write"), "{about}");
    let found = agent.call("map_read", json!({ "project": "boat", "find": "people" })).await;
    assert!(found.contains("web/app.ts"), "{found}");
}

#[tokio::test]
async fn a_map_says_what_stands_out() {
    let (_vera, agent) = mapped().await;
    let overview = async || agent.call("map_read", json!({ "project": "boat" })).await;
    assert!(!overview().await.contains("Stands out"), "folders say nothing about a project");
    agent.call("map_write", description()).await;
    let mut files = small_project();
    files[3]["language"] = json!("typescript");
    scan(&agent, "boat", files.clone()).await;
    // The page calls a route, which does not make them depend on each other.
    let fine = overview().await;
    assert!(fine.contains("No circle crosses regions."), "{fine}");
    assert!(fine.contains("Nothing imports these, as far as a scan can tell: web/app.ts"), "{fine}");

    files[2]["links"] = json!([{ "to": "web/app.ts", "kind": "imports" }]);
    files[3]["links"] = json!([{ "to": "src/api.rs", "kind": "imports" }]);
    scan(&agent, "boat", files).await;
    let tangled = overview().await;
    assert!(
        tangled.contains("A circle across 2 regions with 3 files.")
            && tangled.contains("src/db.rs > web/app.ts > src/api.rs > src/db.rs"),
        "{tangled}"
    );
    assert!(tangled.contains("imported somewhere"), "{tangled}");
}

#[tokio::test]
async fn without_a_scanner_the_ai_lists_the_files() {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    agent.call("start", json!({ "folder": "/code/boat", "create": true })).await;
    agent.call("map_write", description()).await;
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    assert_eq!(map["places"].as_array().unwrap().len(), 5);

    // Names are there as soon as they are spoken of.
    let more = json!({
        "project": "boat",
        "names": ["`./src/db.rs#Db` | Holds the connection."],
        "links": ["src/api.rs#router > src/db.rs#Db | uses", "src/nowhere.rs#x > src/db.rs | uses"],
    });
    let answer = agent.call("map_write", more).await;
    assert!(answer.contains("1 names, 1 links") && answer.contains("src/nowhere.rs"), "{answer}");
    let about = agent.call("map_read", json!({ "project": "boat", "about": "src/db.rs#Db" })).await;
    assert!(about.starts_with("src/db.rs#Db (type)") && about.contains("src/api.rs#router"), "{about}");
    // A scan knows better.
    scan(&agent, "boat", json!([file("src/db.rs", "one", &["Db::open"], json!([]))])).await;
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    assert_eq!(map["names"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_person_has_the_last_word() {
    let (mut vera, agent) = mapped().await;
    agent.call("map_write", description()).await;
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    let region = &map["regions"][0]["id"];
    let text = json!({ "name": "Backend", "summary": "The part without a face." });
    vera.put(&format!("/api/projects/boat/map/regions/{region}"), text).await.ok();
    agent.call("map_write", json!({ "project": "boat", "regions": ["server | Server | Again."] })).await;
    let map = vera.get("/api/projects/boat/map").await.ok().json;
    assert_eq!(map["regions"][0]["name"], "Backend");
}

#[tokio::test]
async fn skills_are_offered_in_the_way_a_program_understands() {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    let skills = agent.mcp("skills/list", json!({})).await.ok().json;
    let skill = &skills["result"]["skills"][0];
    assert_eq!(skill["frontmatter"]["name"], "vibemap");
    let uri = skill["uri"].as_str().unwrap();
    let read = agent.mcp("resources/read", json!({ "uri": uri })).await.ok().json;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert_eq!(skill["resources"][0]["size"], text.len());

    // A program that does not know skills gets the same as a command.
    let prompts = agent.mcp("prompts/list", json!({})).await.ok().json;
    assert_eq!(prompts["result"]["prompts"][0]["name"], "vibemap");
    let input = json!({ "name": "vibemap", "arguments": { "what": "only the server" } });
    let prompt = agent.mcp("prompts/get", input).await.ok().json;
    let text = prompt["result"]["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(text.starts_with("# Vibemap") && text.ends_with("only the server"));
    let text = agent.call("skill_read", json!({ "name": "avarx:vibemap" })).await;
    assert!(text.starts_with("# Vibemap"));
}

#[tokio::test]
async fn a_project_of_real_size_is_taken_in_quickly() {
    let mut vera = Client::signed_in().await;
    let agent = vera.agent().await;
    agent.call("start", json!({ "folder": "/code/big", "create": true })).await;
    let path = |index: usize| format!("src/part{}/file{index}.rs", index % 12);
    let files: Vec<_> = (0..300)
        .map(|index| {
            let links: Vec<_> = (1..14)
                .map(|step| {
                    let to = format!("{}#name{}", path((index * step + 7) % 300), step % 7);
                    json!({ "from": format!("name{}", step % 7), "to": to, "kind": "uses" })
                })
                .collect();
            let names: Vec<_> = (0..7).map(|name| format!("name{name}")).collect();
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            file(&path(index), &index.to_string(), &names, json!(links))
        })
        .collect();
    let started = std::time::Instant::now();
    let reply = scan(&agent, "big", json!(files)).await;
    assert!(reply.contains("300 files, 2100 names"), "{reply}");
    assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
}

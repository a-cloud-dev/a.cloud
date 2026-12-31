use serde_json::{Value, json};

use crate::component_http::file_limits::{Bench, MILL, app, grinding};
use crate::component_http::managed::harbour;
use crate::component_http::store_world::REGISTRY;

const HOST: &str = "second.example.org";

async fn told(bench: &Bench, key: &str, file: &Value) -> (u16, Value) {
    let body = json!({ "wanted": file });
    bench.world.tell(key, "/manage/v1/plan", body).await
}

fn harbour_at(version: &str) -> Value {
    json!({ "harbour": { "version": version, "permissions": ["config"] } })
}

#[tokio::test]
async fn a_key_without_sources_uses_the_ones_that_stand_as_the_file_says() {
    let bench = Bench::open(&[harbour("1.0.0"), harbour("1.1.0")]).await;
    let first = bench.file(&harbour_at("1.0.0"));
    bench.world.applied(&bench.key, &first).await;
    let abilities = ["apps:read", "apps:write"];
    let writer = bench.world.manager_key("home", &abilities, json!({})).await;

    let done = bench
        .world
        .applied(&writer, &bench.file(&harbour_at("1.1.0")))
        .await;

    assert_eq!(done["apps"][0]["action"], "update", "{done}");
}

#[tokio::test]
async fn a_key_without_sources_learns_nothing_about_one_that_stands_differently() {
    let bench = Bench::open(&[harbour("1.0.0")]).await;
    let first = bench.file(&harbour_at("1.0.0"));
    bench.world.applied(&bench.key, &first).await;
    let abilities = ["apps:read", "apps:write", "apps:approve"];
    let writer = bench.world.manager_key("home", &abilities, json!({})).await;
    let with = |field: &str, value: Value| {
        let mut file = first.clone();
        file["sources"][REGISTRY][field] = value;
        file
    };
    let mut unknown = first.clone();
    let source = unknown["sources"][REGISTRY].take();
    unknown["sources"] = json!({ "other": source });
    unknown["apps"]["harbour"]["source"] = json!("other");

    let mut nowhere = first.clone();
    nowhere["apps"]["harbour"]["source"] = json!("other");
    let mut unnamed = first.clone();
    unnamed["sources"] = json!({});
    unnamed["apps"]["harbour"]["source"] = json!(REGISTRY);

    let mut answers = Vec::new();
    for file in [
        with("url", json!("https://moved.example.org/index.json")),
        with("public_key", json!("ab".repeat(32))),
        unknown,
        nowhere,
        unnamed,
    ] {
        let (status, answer) = told(&bench, &writer, &file).await;
        let said = answer.to_string();
        assert_eq!(status, 403, "{answer}");
        assert!(said.contains("sources:write"), "{said}");
        assert!(!said.contains(&bench.shelf.key()), "{said}");
        assert!(!said.contains(&bench.shelf.url), "{said}");
        answers.push(said.replace("other", REGISTRY));
    }
    assert!(answers.iter().all(|one| *one == answers[0]), "{answers:?}");
}

#[tokio::test]
async fn a_key_without_approval_is_told_everything_that_is_new_at_once() {
    let bench = Bench::open(&[grinding(MILL)]).await;
    let mut wanted = app();
    wanted["permissions"] = json!(["config", "servers"]);
    let file = bench.file(&json!({ MILL: wanted }));
    bench.world.applied(&bench.key, &file).await;
    let abilities = ["apps:read", "apps:write"];
    let writer = bench.world.manager_key("home", &abilities, json!({})).await;

    wanted["servers"] = json!([{ "need": "requests", "host": HOST, "port": 443 }]);
    wanted["secrets"] = json!({ "token": { "value": "test-only-7c1e", "host": HOST } });
    wanted["settings"] = json!({ "days": 14 });
    let (status, answer) = told(&bench, &writer, &bench.file(&json!({ MILL: wanted }))).await;

    assert_eq!((status, &answer["code"]), (409, &json!("needs_approval")));
    let problems = answer["problems"].as_array().expect("each thing");
    assert_eq!(problems.len(), 2, "{answer}");
    assert!(problems[0].to_string().contains("Connect to second"));
    assert!(problems[1].to_string().contains("secret token"));
    assert!(!answer.to_string().contains("test-only-7c1e"));
}

#[tokio::test]
async fn a_key_that_only_reads_is_told_what_it_lacks() {
    let bench = Bench::open(&[harbour("1.0.0")]).await;
    let reader = bench.world.manager_key("home", &["apps:read"], json!({}));
    let reader = reader.await;

    let (status, answer) = told(&bench, &reader, &bench.file(&harbour_at("1.0.0"))).await;

    assert_eq!(status, 403, "{answer}");
    let said = answer["sentence"].to_string();
    assert!(said.contains("apps:write"), "{said}");
}

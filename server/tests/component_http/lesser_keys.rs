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

pub fn with_token(value: &str) -> Value {
    let mut wanted = app();
    wanted["permissions"] = json!(["config", "servers"]);
    wanted["servers"] = json!([{ "need": "requests", "host": HOST, "port": 443 }]);
    wanted["secrets"] = json!({ "token": { "value": value, "host": HOST } });
    json!({ MILL: wanted })
}

#[tokio::test]
async fn a_key_without_approval_puts_no_new_value_into_a_secret() {
    let bench = Bench::open(&[grinding(MILL)]).await;
    let first = bench.file(&with_token("test-only-first"));
    bench.world.applied(&bench.key, &first).await;
    let abilities = ["apps:read", "apps:write"];
    let writer = bench.world.manager_key("home", &abilities, json!({})).await;
    let other = bench.file(&with_token("test-only-second"));

    let (status, same) = told(&bench, &writer, &first).await;
    assert_eq!(
        (status, &same["isChanging"]),
        (200, &json!(false)),
        "{same}"
    );
    assert!(!same.to_string().contains("secret"), "{same}");
    let (status, answer) = told(&bench, &writer, &other).await;
    assert_eq!(
        (status, &answer["code"]),
        (409, &json!("needs_approval")),
        "{answer}"
    );
    let problems = answer["problems"].to_string();
    let new = format!("secret token: new value, sent only to {HOST}");
    assert!(problems.contains(&new), "{answer}");

    let body = json!({ "wanted": other, "seen": same["seen"] });
    let (status, late) = bench.world.tell(&bench.key, "/manage/v1/apply", body).await;
    assert_eq!((status, &late["code"]), (409, &json!("changed")), "{late}");
    let (status, plan) = told(&bench, &bench.key, &other).await;
    assert_eq!((status, &plan["isChanging"]), (200, &json!(true)), "{plan}");
    let change = &plan["apps"][0]["changes"][0];
    assert_eq!(
        (&change["mark"], &change["widens"]),
        (&json!("change"), &json!(true))
    );
    assert_eq!(change["says"], json!(new));
    bench.world.applied(&bench.key, &other).await;
    let (_, now) = told(&bench, &writer, &other).await;
    assert_eq!(now["isChanging"], false, "{now}");
    let all = [same, answer, late, plan, now]
        .map(|one| one.to_string())
        .concat();
    assert!(!all.contains("test-only"), "{all}");
}

#[tokio::test]
async fn a_key_without_sources_is_told_only_the_name_of_a_source_that_fails() {
    let bench = Bench::open(&[harbour("1.0.0"), harbour("1.1.0")]).await;
    let first = bench.file(&harbour_at("1.0.0"));
    bench.world.applied(&bench.key, &first).await;
    let abilities = ["apps:read", "apps:write"];
    let writer = bench.world.manager_key("home", &abilities, json!({})).await;
    let file = bench.file(&harbour_at("1.1.0"));
    let said = async |key: &str| {
        let (status, answer) = told(&bench, key, &file).await;
        assert_eq!(status, 422, "{answer}");
        let path = "/manage/v1/apps/harbour/settings?version=1.1.0";
        let (status, settings) = bench.world.ask(key, path).await;
        assert_eq!(status, 422, "{settings}");
        [answer["sentence"].clone(), settings["sentence"].clone()]
    };

    bench.shelf.put("/harbour-1.1.0.acpkg", b"none".to_vec());
    let package = format!("The package of harbour from the source {REGISTRY} cannot be read.");
    assert_eq!(said(&writer).await, [json!(package), json!(package)]);
    bench.shelf.put("/index.json", b"{}".to_vec());
    let index = format!("The source {REGISTRY} cannot be read.");
    assert_eq!(said(&writer).await, [json!(index), json!(index)]);
    let more = said(&bench.key).await;
    assert!(more.iter().all(|one| *one != json!(index)), "{more:?}");
}

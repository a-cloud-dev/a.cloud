use serde_json::{Value, json};

use crate::component_http::file_limits::Bench;
use crate::component_http::managed::harbour;
use crate::component_http::pool_work::{joined, stays};
use crate::component_http::world::World;

const HARBOUR: &str = "harbour";
const ALL: [&str; 5] = [
    "apps:read",
    "apps:write",
    "apps:approve",
    "sources:write",
    "pools:write",
];
const WITHOUT_POOLS: [&str; 4] = ["apps:read", "apps:write", "apps:approve", "sources:write"];

async fn bench() -> (Bench, String) {
    let bench = Bench::open(&[harbour("1.0.0")]).await;
    let key = bench.world.manager_key("home", &ALL, json!({})).await;
    (bench, key)
}

fn file(bench: &Bench, pools: &Value, pool: Option<&str>) -> Value {
    let app = json!({ "version": "1.0.0", "permissions": ["config"], "pool": pool });
    let mut file = bench.file(&json!({ HARBOUR: app }));
    file["pools"] = pools.clone();
    file
}

async fn state(world: &World, key: &str) -> Value {
    let (status, state) = world.ask(key, "/manage/v1/state?set=home").await;
    assert_eq!(status, 200, "{state}");
    state
}

#[tokio::test]
async fn a_plan_says_what_apply_does_with_pools_and_an_export_reads_the_same() {
    let (bench, key) = bench().await;
    let world = &bench.world;
    let mut wanted = file(&bench, &json!({ "talk": { "servers": 1 } }), Some("talk"));

    let made = world.applied(&key, &wanted).await;
    let talk = json!({ "pool": "talk", "mark": "add", "from": null, "to": 1, "running": 0 });
    assert_eq!(made["pools"], json!([talk]));
    let changes = made["apps"][0]["changes"].as_array().expect("changes");
    let placed = changes.iter().find(|one| one["part"] == "pool");
    let placed = placed.expect("a place");
    let says = "works in the pool talk and may use all of its servers";
    assert_eq!(
        (&placed["says"], &placed["widens"]),
        (&json!(says), &json!(true))
    );
    assert_eq!(world.planned(&key, &wanted).await["isChanging"], false);

    let written = state(world, &key).await;
    assert_eq!(written["pools"], wanted["pools"]);
    assert_eq!(written["apps"][HARBOUR]["pool"], "talk");
    assert_eq!(world.planned(&key, &written).await["isChanging"], false);

    wanted["pools"] = json!({ "slow": { "servers": 1 } });
    wanted["apps"][HARBOUR]["pool"] = json!("slow");
    let left = world.planned(&key, &wanted).await;
    let note = left["notes"].to_string();
    assert!(note.contains("The pool talk is in the set"), "{left}");
    wanted["remove"] = json!(true);
    let moved = world.applied(&key, &wanted).await;
    assert_eq!(moved["pools"][1]["mark"], "remove", "{moved}");
    let says = "works in the pool slow, no longer in talk";
    assert_eq!(moved["apps"][0]["changes"][0]["says"], says);

    wanted["apps"][HARBOUR]["pool"] = json!(null);
    wanted["pools"] = json!({});
    let freed = world.applied(&key, &wanted).await;
    let says = "works on the general servers, no longer in the pool slow";
    assert_eq!(freed["apps"][0]["changes"][0]["says"], says);
    let written = state(world, &key).await;
    assert_eq!(written["pools"], json!({}));
    assert_eq!(written["apps"][HARBOUR]["pool"], json!(null));
}

#[tokio::test]
async fn a_plan_names_what_is_wrong_with_pools() {
    let (bench, key) = bench().await;
    let world = &bench.world;
    let none = json!({});
    let one = json!({ "talk": { "servers": 1 } });

    let unknown = world.wrong(&key, &file(&bench, &none, Some("tlak"))).await;
    let says = "There is no pool tlak for harbour. Write [pools.tlak] with servers = 1 into the \
                file.";
    assert_eq!(unknown, [says]);
    let many = json!({ "talk": { "servers": 100 } });
    let many = world.wrong(&key, &file(&bench, &many, None)).await;
    assert!(
        many[0].starts_with("The pools want 100 servers. With the general ones that makes 101"),
        "{many:?}"
    );
    let zero = json!({ "wanted": file(&bench, &json!({ "talk": { "servers": 0 } }), None) });
    let (status, zero) = world.tell(&key, "/manage/v1/plan", zero).await;
    assert_eq!(status, 422, "{zero}");
    let mut most = file(&bench, &one, Some("talk"));
    most["apps"][HARBOUR]["most"] = json!(50);
    let most = world.wrong(&key, &most).await;
    let says = "harbour cannot be held to a share of a server. Take most out, or give it a pool.";
    assert_eq!(most, [says]);

    let other = world.manager_key("other", &ALL, json!({})).await;
    let mut foreign = json!({ "set": "home", "pools": one });
    world.applied(&other, &foreign).await;
    let refused = world.wrong(&key, &foreign).await;
    assert_eq!(refused, ["The pool talk is managed by other."]);
    foreign["set"] = json!("second");
    let refused = world.wrong(&other, &foreign).await;
    assert_eq!(refused, ["The pool talk belongs to the set home."]);
}

#[tokio::test]
async fn how_many_servers_run_is_told_and_does_not_make_a_plan_old() {
    let (bench, key) = bench().await;
    let world = &bench.world;
    let wanted = file(&bench, &json!({ "talk": { "servers": 1 } }), Some("talk"));
    let before = world.planned(&key, &wanted).await;

    joined(&world.app, "").await;
    joined(&world.database.process().await, "talk").await;
    stays(&world.app).await;

    let body = json!({ "wanted": wanted, "seen": before["seen"] });
    let (status, done) = world.tell(&key, "/manage/v1/apply", body).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(before["pools"][0]["running"], 0);
    assert_eq!(done["pools"][0]["running"], 1);
}

#[tokio::test]
async fn a_key_without_pools_uses_the_one_its_app_is_in_and_changes_none() {
    let (bench, key) = bench().await;
    let world = &bench.world;
    let one = json!({ "talk": { "servers": 1 }, "slow": { "servers": 1 } });
    world.applied(&key, &file(&bench, &one, Some("talk"))).await;
    let writer = world.manager_key("home", &WITHOUT_POOLS, json!({})).await;

    let own = json!({ "talk": { "servers": 1 } });
    let same = world
        .planned(&writer, &file(&bench, &own, Some("talk")))
        .await;
    assert_eq!(same["isChanging"], false, "{same}");
    let unnamed = world
        .planned(&writer, &file(&bench, &json!({}), None))
        .await;
    assert_eq!(unnamed["isChanging"], false, "{unnamed}");
    let note = unnamed["apps"][0]["notes"].to_string();
    assert!(note.contains("It works in the pool talk"), "{note}");

    for wanted in [
        file(&bench, &json!({ "talk": { "servers": 2 } }), Some("talk")),
        file(&bench, &json!({ "slow": { "servers": 1 } }), Some("talk")),
        file(&bench, &own, Some("slow")),
        file(&bench, &json!({ "none": { "servers": 1 } }), Some("talk")),
    ] {
        let body = json!({ "wanted": wanted });
        let (status, answer) = world.tell(&writer, "/manage/v1/plan", body).await;
        assert_eq!(status, 403, "{answer}");
        assert!(answer.to_string().contains("pools:write"), "{answer}");
    }
}

#[tokio::test]
async fn a_limited_key_learns_no_other_app_and_no_other_pool() {
    let bench = Bench::open(&[
        harbour("1.0.0"),
        crate::component_http::file_limits::grinding("mill"),
    ])
    .await;
    let world = &bench.world;
    let key = world.manager_key("home", &ALL, json!({})).await;
    let mut wanted = bench.file(&json!({
        HARBOUR: { "version": "1.0.0", "permissions": ["config"], "pool": "talk" },
        "mill": { "version": "1.0.0", "permissions": ["config", "servers"], "pool": "talk" },
    }));
    wanted["pools"] = json!({ "talk": { "servers": 1 }, "slow": { "servers": 1 } });
    world.applied(&key, &wanted).await;
    let reach = json!({ "apps": [HARBOUR] });
    let limited = world.manager_key("home", &WITHOUT_POOLS[..3], reach).await;

    let written = state(world, &limited).await;
    assert_eq!(written["pools"], json!({ "talk": { "servers": 1 } }));
    let same = world.planned(&limited, &written).await;
    assert_eq!(same["isChanging"], false, "{same}");
    let empty = json!({ "set": "home" });
    let nothing = world.planned(&limited, &empty).await;
    assert_eq!(nothing["pools"], json!([]));
    let notes = nothing["notes"].to_string();
    assert!(notes.contains("harbour is in the set"), "{notes}");
    for other in ["talk", "slow", "mill"] {
        assert!(!notes.contains(other), "{notes}");
    }

    let mut answers = Vec::new();
    for pool in ["slow", "never-there"] {
        let body = json!({ "wanted": { "set": "home", "pools": { pool: { "servers": 1 } } } });
        let (status, answer) = world.tell(&limited, "/manage/v1/plan", body).await;
        answers.push((status, answer.to_string().replace(pool, "NAMED")));
    }
    assert_eq!(answers[0].0, 403, "{answers:?}");
    assert_eq!(answers[0], answers[1]);
    let told = format!("{written}{same}{nothing}{answers:?}");
    assert!(!told.contains("mill"), "{told}");
}

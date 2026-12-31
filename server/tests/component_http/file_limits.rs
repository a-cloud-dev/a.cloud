use std::collections::BTreeSet;

use acloud_core::Cloud;
use acloud_core::iam::By;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::managed::{EVERYTHING, harbour};
use crate::component_http::store_world::{REGISTRY, Release, Shelf, release};
use crate::component_http::world::World;

pub const MILL: &str = "mill";
const MIDDLE: &str = "chain-middle";
const WHEEL: &str = "wheel";
const FIRST: &str = "first.example.org";
const SECOND: &str = "second.example.org";
const VALUE: &str = "test-only-4f81c2";
const SECTIONS: &str = "[servers.requests]\nmany = true\nwhy = { en = \"Sends your requests\" }\n\
    [secrets]\ntoken = \"Token of the first server\"\nother = \"Token of the second server\"\n\
    [config.instance.days]\ntype = \"integer\"\ndefault = \"7\"\n";

pub fn grinding(id: &'static str) -> Release {
    Release {
        scopes: r#""acloud:platform/config", "acloud:platform/servers""#,
        sections: SECTIONS,
        ..release(id, "1.0.0", Fixture::Tail)
    }
}

fn server(host: &str, in_network: bool) -> Value {
    json!({ "need": "requests", "host": host, "port": 443, "in_network": in_network })
}

fn secret(host: &str) -> Value {
    json!({ "value": VALUE, "host": host })
}

pub fn app() -> Value {
    json!({ "version": "1.0.0", "permissions": ["config", "servers"] })
}

pub struct Bench {
    pub world: World,
    pub shelf: Shelf,
    pub key: String,
}

impl Bench {
    pub async fn open(releases: &[Release]) -> Self {
        let world = World::new().await;
        let shelf = Shelf::open().await;
        shelf.publish(releases);
        let key = world.manager_key("home", &EVERYTHING, json!({})).await;
        Self { world, shelf, key }
    }

    pub fn file(&self, apps: &Value) -> Value {
        let mut apps = apps.clone();
        for app in apps.as_object_mut().expect("apps").values_mut() {
            app["source"] = json!(REGISTRY);
        }
        json!({
            "set": "home",
            "sources": { REGISTRY: {
                "name": "Fixtures", "url": format!("{}/index.json", self.shelf.url),
                "public_key": self.shelf.key(),
            }},
            "apps": apps,
        })
    }

    async fn state(&self) -> Value {
        let (status, state) = self.world.ask(&self.key, "/manage/v1/state?set=home").await;
        assert_eq!(status, 200, "{state}");
        state
    }

    pub async fn sources(&self) -> (Vec<String>, Vec<String>) {
        let cloud = self.world.app.resolve::<Cloud>().await;
        let mut c = cloud.connection().await.expect("a connection");
        let known = acloud_apps::registries::list(&mut c)
            .await
            .expect("sources");
        let trusted = acloud_apps::trusted(&mut c).await.expect("trusted");
        (known.into_iter().map(|one| one.id).collect(), trusted)
    }
}

#[tokio::test]
async fn a_limited_key_learns_nothing_about_an_app_beyond_it() {
    let bench = Bench::open(&[harbour("1.0.0"), grinding(MILL)]).await;
    let apps = json!({ MILL: { "version": "1.0.0", "permissions": ["config", "servers"],
        "servers": [server(FIRST, false)], "secrets": { "token": secret(FIRST) } } });
    bench.world.applied(&bench.key, &bench.file(&apps)).await;
    let reach = json!({ "apps": ["harbour"] });
    let abilities = ["apps:read", "apps:write", "apps:approve"];
    let limited = bench.world.manager_key("home", &abilities, reach).await;

    let mut answers = Vec::new();
    for id in [MILL, "never-there"] {
        for wrong in [
            json!({ "version": "1.0.0", "permissions": ["config", "servers"],
                "secrets": { "token": { "host": FIRST } } }),
            json!({ "version": "9.0.0" }),
            json!({ "version": "1.0.0", "secrets": { "token": { "host": "guess" } } }),
        ] {
            let wanted = json!({ "wanted": { "set": "home", "apps": { id: wrong } } });
            let (status, answer) = bench.world.tell(&limited, "/manage/v1/plan", wanted).await;
            let sentence = answer["sentence"].to_string().replace(id, "NAMED");
            answers.push((status, answer["code"].clone(), sentence));
        }
    }
    let (status, code, _) = &answers[0];
    assert_eq!((*status, code), (403, &json!("forbidden")));
    assert!(answers.iter().all(|one| one == &answers[0]), "{answers:?}");

    let own = json!({ "wanted": { "set": "home", "apps": {} } });
    let (status, plan) = bench.world.tell(&limited, "/manage/v1/plan", own).await;
    assert_eq!((status, &plan["notes"]), (200, &json!([])), "{plan}");
}

#[tokio::test]
async fn a_limited_key_connects_to_no_app_it_cannot_see() {
    let bench = Bench::open(&[grinding(MILL), release(MIDDLE, "1.0.0", Fixture::Middle)]).await;
    let file = bench.file(&json!({ MILL: app() }));
    bench.world.applied(&bench.key, &file).await;
    let reach = json!({ "apps": [MIDDLE] });
    let abilities = ["apps:read", "apps:write", "apps:approve"];
    let limited = bench.world.manager_key("home", &abilities, reach).await;

    let mut answers = Vec::new();
    for named in [MILL, "never-there"] {
        let consumer =
            json!({ "version": "1.0.0", "permissions": ["config"], "connections": [named] });
        let wanted = json!({ "wanted": { "set": "home", "apps": { MIDDLE: consumer } } });
        let (status, answer) = bench.world.tell(&limited, "/manage/v1/plan", wanted).await;
        answers.push((status, answer.to_string().replace(named, "NAMED")));
    }

    assert_eq!(answers[0].0, 422, "{answers:?}");
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn a_server_that_leaves_the_own_network_keeps_its_secret() {
    let bench = Bench::open(&[grinding(MILL)]).await;
    let mut wanted = app();
    wanted["servers"] = json!([server(FIRST, true)]);
    wanted["secrets"] = json!({ "token": secret(FIRST) });
    let file = bench.file(&json!({ MILL: wanted }));
    bench.world.applied(&bench.key, &file).await;

    wanted["servers"] = json!([server(FIRST, false)]);
    wanted["secrets"] = json!({ "token": { "host": FIRST } });
    let file = bench.file(&json!({ MILL: wanted }));
    let done = bench.world.applied(&bench.key, &file).await;

    let said = &done["apps"][0]["changes"];
    assert_eq!(said.as_array().map(Vec::len), Some(1), "{done}");
    let state = bench.state().await;
    assert_eq!(state["apps"][MILL]["servers"][0]["in_network"], false);
    assert_eq!(state["apps"][MILL]["secrets"]["token"]["host"], FIRST);
}

#[tokio::test]
async fn a_secret_whose_server_goes_is_named_before_it_is_forgotten() {
    let bench = Bench::open(&[grinding(MILL)]).await;
    let mut wanted = app();
    wanted["servers"] = json!([server(FIRST, false)]);
    wanted["secrets"] = json!({ "token": secret(FIRST) });
    let file = bench.file(&json!({ MILL: wanted }));
    bench.world.applied(&bench.key, &file).await;

    wanted["servers"] = json!([]);
    wanted["secrets"] = json!({ "token": { "host": FIRST } });
    let file = bench.file(&json!({ MILL: wanted }));
    let wrong = bench.world.wrong(&bench.key, &file).await;
    assert!(
        wrong[0].contains("no longer one of its servers"),
        "{wrong:?}"
    );

    wanted["secrets"] = json!({});
    let file = bench.file(&json!({ MILL: wanted }));
    let plan = bench.world.planned(&bench.key, &file).await;
    let said = plan["apps"][0]["changes"].as_array().expect("changes");
    let secret = said.iter().find(|one| one["part"] == "secret");
    let secret = secret.expect("the secret is named");
    assert_eq!(secret["mark"], "remove", "{plan}");
    assert!(secret["says"].to_string().contains(FIRST), "{plan}");
    assert_eq!(plan["apps"][0]["notes"], json!([]), "{plan}");
}

fn words(value: &Value) -> BTreeSet<String> {
    match value {
        Value::Array(all) => all.iter().map(shown).collect(),
        Value::Object(all) => all
            .iter()
            .map(|(name, value)| format!("{name} {}", shown(value)))
            .collect(),
        Value::Null => BTreeSet::new(),
        other => BTreeSet::from([shown(other)]),
    }
}

fn shown(value: &Value) -> String {
    match value {
        Value::Object(all) if all.contains_key("need") => {
            let network = if all["in_network"] == true {
                " in the own network"
            } else {
                ""
            };
            format!("{}{network}", all["host"].as_str().unwrap_or_default())
        }
        Value::Object(all) => all["host"].as_str().unwrap_or_default().to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn unsaid(before: &Value, after: &Value, plan: &Value) -> Vec<String> {
    let nothing = json!({});
    let mut missing = Vec::new();
    for id in [MILL, WHEEL, "harbour"] {
        let planned = plan["apps"].as_array().into_iter().flatten();
        let own: Vec<&Value> = planned.filter(|one| one["app"] == id).collect();
        let to = own.first().map_or(&Value::Null, |one| &one["to"]);
        if after["apps"][id]["version"] != *to {
            missing.push(format!("{id} is at another version"));
        }
        let said: Vec<&Value> = own
            .iter()
            .filter_map(|one| one["changes"].as_array())
            .flatten()
            .collect();
        let said: Vec<&str> = said
            .into_iter()
            .filter_map(|one| one["says"].as_str())
            .collect();
        let (old, new) = (&before["apps"][id], &after["apps"][id]);
        let old = if old.is_null() { &nothing } else { old };
        let new = if new.is_null() { &nothing } else { new };
        let is_new = old == &nothing && new != &nothing;
        for part in [
            "permissions",
            "connections",
            "events",
            "settings",
            "secrets",
            "servers",
        ] {
            let (old, new) = (words(&old[part]), words(&new[part]));
            for one in old.symmetric_difference(&new) {
                let mut words = one.split(' ');
                let words: Vec<&str> = if part == "settings" {
                    words.next().into_iter().collect()
                } else {
                    words.collect()
                };
                let named = said
                    .iter()
                    .any(|line| words.iter().all(|word| line.contains(word)));
                if !named {
                    missing.push(format!("{id} {part}: {one}"));
                }
            }
        }
        if !is_new
            && old["enabled"] != new["enabled"]
            && !said.iter().any(|line| line.contains("switched"))
        {
            missing.push(format!("{id} is switched"));
        }
    }
    missing
}

#[tokio::test]
async fn a_plan_never_says_less_than_applying_it_does() {
    let bench = Bench::open(&[grinding(MILL), grinding(WHEEL), harbour("1.0.0")]).await;
    let mut mill = app();
    mill["servers"] = json!([server(FIRST, true), server(SECOND, true)]);
    mill["secrets"] = json!({ "token": secret(FIRST), "other": secret(SECOND) });
    mill["settings"] = json!({ "days": 30 });
    let harbour = json!({ "version": "1.0.0", "permissions": ["config"] });
    let file = bench.file(&json!({ MILL: mill, "harbour": harbour }));
    bench.world.applied(&bench.key, &file).await;
    let before = bench.state().await;

    let mut mill = app();
    mill["servers"] = json!([server(SECOND, false)]);
    let mut wheel = app();
    wheel["servers"] = json!([server(FIRST, true)]);
    wheel["secrets"] = json!({ "token": secret(FIRST) });
    let off = json!({ "version": "1.0.0", "permissions": ["config"], "enabled": false });
    let file = bench.file(&json!({ MILL: mill, WHEEL: wheel, "harbour": off }));
    let plan = bench.world.applied(&bench.key, &file).await;
    let after = bench.state().await;

    assert_ne!(before, after);
    assert_eq!(
        unsaid(&before, &after, &plan),
        Vec::<String>::new(),
        "{plan}"
    );
    assert_eq!(
        after["apps"][MILL]["secrets"],
        json!({ "other": { "value": null, "host": SECOND } })
    );
    let again = bench.world.planned(&bench.key, &after).await;
    assert_eq!(again["isChanging"], false, "{again}");
}

#[tokio::test]
async fn a_failed_run_takes_back_the_source_and_the_trust_it_brought() {
    let mut broken = grinding(MILL);
    let statement = b"CREATE TABLE a (id bigint PRIMARY KEY); CREATE TABLE a (id bigint);".to_vec();
    broken.assets.push(("migrations/0001_notes.sql", statement));
    broken.scopes = r#""acloud:platform/config", "acloud:platform/servers", "acloud:platform/sql""#;
    let bench = Bench::open(&[broken]).await;
    let before = bench.sources().await;
    let mut wanted = app();
    wanted["permissions"] = json!(["config", "servers", "sql"]);
    let file = bench.file(&json!({ MILL: wanted }));

    let plan = bench.world.planned(&bench.key, &file).await;
    let lines = plan["sources"].to_string();
    assert!(lines.contains(&bench.shelf.key()), "{lines}");
    let body = json!({ "wanted": file, "seen": plan["seen"] });
    let (status, answer) = bench.world.tell(&bench.key, "/manage/v1/apply", body).await;

    assert!(status >= 400, "{answer}");
    assert_eq!(bench.sources().await, before, "{answer}");
}

#[tokio::test]
async fn an_access_in_the_address_of_a_source_is_not_given_out() {
    let bench = Bench::open(&[harbour("1.0.0")]).await;
    bench.world.subscribe(&bench.shelf).await;
    bench.world.take_offer("harbour").await;
    let cloud = bench.world.app.resolve::<Cloud>().await;
    let mut c = cloud.connection().await.expect("a connection");
    let known = acloud_apps::registries::list(&mut c)
        .await
        .expect("sources");
    drop(c);
    let source = known.into_iter().find(|one| one.id == REGISTRY);
    let source = source.expect("the source");
    let closed = acloud_apps::PluginRegistry {
        url: source.url.replace("http://", "http://me:hidden@"),
        ..source.clone()
    };
    let mut tx = cloud.base.begin();
    let by = By::System("test");
    let kept = acloud_apps::registries::add(&mut tx, &closed, &by).await;
    assert_eq!(kept.expect("kept").url, closed.url);
    tx.commit().await.expect("committed");

    let taken = json!({ "set": "home", "sources": [REGISTRY], "apps": ["harbour"] });
    let (status, answer) = bench
        .world
        .tell(&bench.key, "/manage/v1/adopt", taken)
        .await;
    assert_eq!(status, 204, "{answer}");

    let state = bench.state().await;
    assert!(!state.to_string().contains("hidden"), "{state}");
    assert_eq!(state["sources"][REGISTRY]["url"], json!(source.url));
    let again = bench.world.planned(&bench.key, &state).await;
    assert_eq!(again["isChanging"], false, "{again}");
    assert!(again["notes"].to_string().contains("It stays."), "{again}");
}

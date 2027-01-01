use acloud_core::Cloud;
use acloud_core::testing::aging::close_every_source;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::managed::{EVERYTHING, harbour};
use crate::component_http::store_world::{REGISTRY, Shelf};
use crate::component_http::world::World;

const HARBOUR: &str = "harbour";

impl World {
    pub async fn tell(&self, key: &str, path: &str, body: Value) -> (u16, Value) {
        let response = self
            .app
            .post(path)
            .header("x-acloud-zone", "admin")
            .header("authorization", format!("Bearer {key}"))
            .json(body)
            .await;
        let answer = serde_json::from_str(&response.text()).unwrap_or_default();
        (response.status().as_u16(), answer)
    }

    pub async fn planned(&self, key: &str, wanted: &Value) -> Value {
        let (status, plan) = self
            .tell(key, "/manage/v1/plan", json!({ "wanted": wanted }))
            .await;
        assert_eq!(status, 200, "{plan}");
        plan
    }

    pub async fn applied(&self, key: &str, wanted: &Value) -> Value {
        let plan = self.planned(key, wanted).await;
        let body = json!({ "wanted": wanted, "seen": plan["seen"] });
        let (status, done) = self.tell(key, "/manage/v1/apply", body).await;
        assert_eq!(status, 200, "{done}");
        done
    }

    pub async fn without_the_store_on_the_internet(&self) {
        let cloud = self.app.resolve::<Cloud>().await;
        close_every_source(&cloud.owner)
            .await
            .expect("closed sources");
    }

    pub async fn wrong(&self, key: &str, wanted: &Value) -> Vec<String> {
        let (status, answer) = self
            .tell(key, "/manage/v1/plan", json!({ "wanted": wanted }))
            .await;
        assert_eq!(status, 422, "{answer}");
        serde_json::from_value(answer["problems"].clone()).expect("problems")
    }
}

pub fn file(shelf: &Shelf, version: &str) -> Value {
    json!({
        "set": "office",
        "sources": { REGISTRY: {
            "name": "Fixtures", "url": format!("{}/index.json", shelf.url),
            "public_key": shelf.key(),
        }},
        "apps": { HARBOUR: {
            "version": version, "permissions": ["config"], "source": REGISTRY,
        } },
    })
}

pub async fn opened() -> (World, Shelf, String) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[harbour("1.0.0"), harbour("1.1.0")]);
    let key = world
        .manager_key("terraform-prod", &EVERYTHING, json!({}))
        .await;
    (world, shelf, key)
}

#[tokio::test]
async fn a_file_installs_changes_and_removes_an_app() {
    let (world, shelf, key) = opened().await;
    let mut wanted = file(&shelf, "1.0.0");
    let (before, _) = world.traces().await;

    let plan = world.planned(&key, &wanted).await;
    assert_eq!(plan["isChanging"], true, "{plan}");
    assert_eq!(plan["apps"][0]["action"], "install");
    assert_eq!(world.traces().await.0, before);

    world.applied(&key, &wanted).await;
    let again = world.planned(&key, &wanted).await;
    assert_eq!(again["isChanging"], false, "{again}");

    wanted["apps"][HARBOUR]["settings"] = json!({ "days": 30 });
    let changed = world.applied(&key, &wanted).await;
    assert_eq!(
        changed["apps"][0]["changes"],
        json!([{ "mark": "add", "part": "setting", "name": "days",
            "says": "setting days: 7 (default) -> 30", "widens": false }])
    );

    wanted["apps"][HARBOUR]["version"] = json!("1.1.0");
    let updated = world.applied(&key, &wanted).await;
    assert_eq!(updated["apps"][0]["action"], "update", "{updated}");
    let (status, state) = world.ask(&key, "/manage/v1/state?set=office").await;
    assert_eq!(status, 200, "{state}");
    assert_eq!(state["apps"][HARBOUR]["version"], "1.1.0");
    assert_eq!(state["apps"][HARBOUR]["settings"], json!({ "days": 30 }));
    let written = world.planned(&key, &state).await;
    assert_eq!(written["isChanging"], false, "{written}");

    wanted["apps"][HARBOUR]["enabled"] = json!(false);
    let off = world.applied(&key, &wanted).await;
    assert_eq!(off["apps"][0]["changes"][0]["says"], "switched off");
    assert_eq!(off["version"], 1);

    wanted["apps"] = json!({});
    let left = world.planned(&key, &wanted).await;
    assert_eq!(left["isChanging"], false, "{left}");
    assert!(
        left["notes"][0]
            .as_str()
            .is_some_and(|note| note.starts_with(HARBOUR))
    );
    wanted["remove"] = json!(true);
    let gone = world.applied(&key, &wanted).await;
    assert_eq!(gone["apps"][0]["action"], "remove", "{gone}");
    let (_, state) = world.ask(&key, "/manage/v1/state?set=office").await;
    assert_eq!(state["apps"], json!({}));
}

#[tokio::test]
async fn a_plan_names_everything_that_is_wrong_in_plain_sentences() {
    let (world, shelf, key) = opened().await;
    let mut wanted = file(&shelf, "1.0.0");
    wanted["apps"][HARBOUR]["settings"] = json!({ "days": "30", "weeks": 2 });
    wanted["apps"][HARBOUR]["permissions"] = json!(["people"]);

    let problems = world.wrong(&key, &wanted).await;

    let told = |part: &str| problems.iter().any(|one| one.contains(part));
    assert!(told("has no setting weeks. It has: days."), "{problems:?}");
    assert!(
        told("days of harbour must be a whole number."),
        "{problems:?}"
    );
    assert!(told("(config). Add it to permissions."), "{problems:?}");
    assert!(
        told("does not ask for the permission people."),
        "{problems:?}"
    );
    let missing = world.wrong(&key, &file(&shelf, "9.0.0")).await;
    assert_eq!(
        missing,
        ["harbour 9.0.0 is in no source. There is: 1.0.0, 1.1.0."]
    );
    let (status, _) = world
        .tell(&key, "/manage/v1/plan", json!({"wanted": {"aps": {}}}))
        .await;
    assert_eq!(status, 422);
}

#[tokio::test]
async fn only_the_plan_that_was_seen_is_applied() {
    let (world, shelf, key) = opened().await;
    let wanted = file(&shelf, "1.0.0");
    let seen = world.planned(&key, &wanted).await["seen"].clone();

    let other = json!({ "wanted": file(&shelf, "1.1.0"), "seen": seen });
    let (status, answer) = world.tell(&key, "/manage/v1/apply", other).await;
    assert_eq!((status, &answer["code"]), (409, &json!("changed")));

    let body = json!({ "wanted": wanted, "seen": seen });
    let (status, answer) = world.tell(&key, "/manage/v1/apply", body.clone()).await;
    assert_eq!(status, 200, "{answer}");
    let (status, answer) = world.tell(&key, "/manage/v1/apply", body).await;
    assert_eq!((status, &answer["code"]), (409, &json!("changed")));
}

#[tokio::test]
async fn a_key_without_approval_only_plans_and_moves_nothing_new() {
    let (world, shelf, _) = opened().await;
    let writer = world
        .manager_key(
            "small",
            &["apps:read", "apps:write", "sources:write"],
            json!({}),
        )
        .await;
    let reader = world.manager_key("reader", &["apps:read"], json!({})).await;
    let wanted = json!({ "wanted": file(&shelf, "1.0.0") });

    let (status, answer) = world.tell(&writer, "/manage/v1/plan", wanted.clone()).await;
    assert_eq!((status, &answer["code"]), (409, &json!("needs_approval")));
    let (status, answer) = world.tell(&reader, "/manage/v1/plan", wanted.clone()).await;
    assert_eq!((status, &answer["code"]), (403, &json!("forbidden")));
    let (status, _) = world
        .tell("acmanage_wrong", "/manage/v1/plan", wanted)
        .await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn an_app_set_up_by_hand_is_taken_in_first() {
    let (world, shelf, key) = opened().await;
    world.subscribe(&shelf).await;
    world.take_offer(HARBOUR).await;
    let mut wanted = file(&shelf, "1.1.0");
    wanted["set"] = json!("main");

    let body = json!({ "wanted": wanted });
    let (status, answer) = world.tell(&key, "/manage/v1/plan", body).await;
    assert_eq!(
        (status, &answer["code"]),
        (409, &json!("not_taken")),
        "{answer}"
    );

    let taken = json!({ "set": "main", "sources": [REGISTRY], "apps": [HARBOUR] });
    let (status, answer) = world.tell(&key, "/manage/v1/adopt", taken).await;
    assert_eq!(status, 204, "{answer}");
    let plan = world.planned(&key, &wanted).await;
    assert_eq!(plan["isChanging"], false, "{plan}");

    let emergency = format!("/admin/apps/{HARBOUR}/emergency");
    let stop = json!({"reason": "sends to wrong people", "withdraw": {"kind": "app"}});
    let (status, body) = world.admin_send("POST", &emergency, stop).await;
    assert_eq!(status, 302, "{body}");
    let (status, answer) = world
        .tell(&key, "/manage/v1/plan", json!({ "wanted": wanted }))
        .await;
    assert_eq!((status, &answer["code"]), (409, &json!("stopped")));
    assert_eq!(answer["parts"]["why"], "sends to wrong people");
}

#[tokio::test]
async fn the_settings_of_a_version_are_listed_from_its_package() {
    let (world, shelf, key) = opened().await;
    world.without_the_store_on_the_internet().await;
    world.subscribe(&shelf).await;

    let path = format!("/manage/v1/apps/{HARBOUR}/settings");
    let (status, offered) = world.ask(&key, &path).await;
    assert_eq!(status, 200, "{offered}");
    assert_eq!(offered["version"], "1.1.0");
    let exact = format!("{path}?version=1.0.0");
    let (_, offered) = world.ask(&key, &exact).await;
    assert_eq!(offered["version"], "1.0.0");
    assert_eq!(
        offered["settings"][0],
        json!({"name": "days", "kind": "a whole number", "default": 7,
            "required": false, "meaning": "", "isSecret": false})
    );
}

#[tokio::test]
async fn a_source_that_does_not_answer_asks_for_the_name_of_the_right_one() {
    let (world, shelf, key) = opened().await;
    let mut wanted = file(&shelf, "1.0.0");
    wanted["sources"]["closed"] = json!({
        "name": "Closed", "url": "http://127.0.0.1:1/index.json", "public_key": shelf.key(),
    });
    let named = json!({ "wanted": wanted.clone() });
    let app = wanted["apps"][HARBOUR].as_object_mut().expect("an app");
    app.remove("source");

    let (found, plan) = world.tell(&key, "/manage/v1/plan", named).await;
    let body = json!({ "wanted": wanted });
    let (status, answer) = world.tell(&key, "/manage/v1/plan", body).await;

    assert_eq!((found, status), (200, 422), "{plan} {answer}");
    let problems = answer["problems"].to_string();
    assert!(
        problems.contains("The source closed cannot be read"),
        "{problems}"
    );
    assert!(problems.contains("name that one with source"), "{problems}");
}

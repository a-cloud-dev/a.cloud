use acloud_apps::management::{Owned, adopt};
use acloud_core::Cloud;
use acloud_core::iam::{By, Client};
use acloud_core::testing::committed;
use acloud_people::managers::open_key;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::recorded::newest;
use crate::component_http::store_world::{REGISTRY, Release, Shelf, release};
use crate::component_http::world::World;

pub const EVERYTHING: [&str; 4] = ["apps:read", "apps:write", "apps:approve", "sources:write"];
const HARBOUR: &str = "harbour";
const DAYS: &str = "[config.instance.days]\ntype = \"integer\"\ndefault = \"7\"\n";

pub fn harbour(version: &'static str) -> Release {
    Release {
        sections: DAYS,
        ..release(HARBOUR, version, Fixture::Tail)
    }
}

impl World {
    pub async fn manager_key(&self, manager: &str, abilities: &[&str], more: Value) -> String {
        let mut wanted = json!({
            "manager": manager, "name": "ci", "abilities": abilities, "days": 30,
            "takesOver": true,
        });
        for (field, value) in more.as_object().into_iter().flatten() {
            wanted[field] = value.clone();
        }
        let (status, body) = self
            .admin_send("POST", "/admin/managers/keys", wanted)
            .await;
        assert_eq!(status, 201, "{body}");
        let made: Value = serde_json::from_str(&body).expect("a key");
        made["secret"].as_str().expect("a secret").to_owned()
    }

    pub async fn ask(&self, key: &str, path: &str) -> (u16, Value) {
        let response = self
            .app
            .get(path)
            .header("x-acloud-zone", "admin")
            .header("authorization", format!("Bearer {key}"))
            .await;
        let body = serde_json::from_str(&response.text()).unwrap_or_default();
        (response.status().as_u16(), body)
    }

    async fn page_of_keys(&self) -> Value {
        let page = self
            .app
            .get("/admin/managers")
            .acting_as(&self.admin)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .await;
        let page = serde_json::to_value(page.assert_inertia().page()).expect("a page");
        page["props"].clone()
    }

    async fn visit_as_page(&self, method: &str, path: &str, body: Value) -> TestResponse {
        let request = match method {
            "PUT" => self.app.put(path),
            _ => self.app.delete(path),
        };
        request
            .acting_as(&self.admin)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .header("x-inertia", "true")
            .json(body)
            .header("accept", "text/html, application/xhtml+xml")
            .await
    }

    pub async fn taken_by(&self, key: &str, what: Owned<'_>) {
        let cloud = self.app.resolve::<Cloud>().await;
        let opened = committed(&cloud, async |tx| open_key(tx, key, "127.0.0.1").await)
            .await
            .expect("the key opens");
        let key = opened.on("office").expect("a set");
        let by = By::Manager(&cloud.iam, key, Client::default());
        self.taken(&by, what).await;
    }

    pub async fn taken(&self, by: &By<'_>, what: Owned<'_>) {
        let cloud = self.app.resolve::<Cloud>().await;
        committed(&cloud, async |tx| adopt(tx, what, by).await)
            .await
            .expect("taken in");
    }
}

#[tokio::test]
async fn a_key_is_shown_once_and_opens_only_the_door_for_machines() {
    let world = World::new().await;
    let key = world
        .manager_key("terraform-prod", &["apps:read"], json!({}))
        .await;

    let (status, view) = world.ask(&key, "/manage/v1/key").await;

    assert_eq!((status, &view["manager"]), (200, &json!("terraform-prod")));
    assert_eq!(view["abilities"], json!(["apps:read"]));
    for elsewhere in ["/admin/managers/keys", "/admin/users", "/mcp", "/files"] {
        let (status, _) = world.ask(&key, elsewhere).await;
        assert!(!(200..300).contains(&status), "{elsewhere}: {status}");
    }
    let (status, _) = world.ask(&format!("{key}x"), "/manage/v1/key").await;
    assert_eq!(status, 401);
    let (status, _) = world.ask("acm_an-agent", "/manage/v1/key").await;
    assert_eq!(status, 401);
    let outside = world
        .manager_key(
            "elsewhere",
            &["apps:read"],
            json!({"networks": ["192.0.2.0/24"]}),
        )
        .await;
    assert_eq!(world.ask(&outside, "/manage/v1/key").await.0, 401);
    let trail: Vec<String> = newest(&world, 50)
        .await
        .iter()
        .filter(|event| event.action.starts_with("manager."))
        .map(|event| format!("{event:?}"))
        .collect();
    assert!(trail.iter().any(|event| event.contains("terraform-prod")));
    assert!(!trail.iter().any(|event| event.contains(&key)));
}

#[tokio::test]
async fn wrong_keys_are_slowed_down_and_never_lock_out_the_right_one() {
    let world = World::new().await;
    let key = world
        .manager_key("terraform-prod", &["apps:read"], json!({}))
        .await;
    let mut answers = Vec::new();
    while answers.last() != Some(&429) && answers.len() < 60 {
        answers.push(world.ask("acmanage_wrong", "/manage/v1/key").await.0);
    }

    assert!(answers.len() > 10, "{answers:?}");
    assert_eq!(answers.pop(), Some(429));
    assert!(answers.iter().all(|answer| *answer == 401), "{answers:?}");
    assert_eq!(world.ask(&key, "/manage/v1/key").await.0, 200);
}

#[tokio::test]
async fn only_an_administrator_who_confirmed_makes_a_key() {
    let world = World::new().await;
    let wanted = json!({"manager": "home", "name": "ci", "abilities": ["apps:read"], "days": 30});
    let unconfirmed = world
        .app
        .post("/admin/managers/keys")
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(wanted.clone())
        .await;
    assert!(unconfirmed.status().as_u16() >= 400);
    let mut wanted = wanted;
    wanted["abilities"] = json!(["sources:write"]);
    for (field, value) in [
        ("days", json!(366)),
        ("manager", json!("No Name")),
        ("abilities", json!([])),
        ("apps", json!(["mail"])),
        ("networks", json!(["nowhere"])),
    ] {
        let mut wrong = wanted.clone();
        wrong[field] = value;
        let (status, body) = world
            .admin_send("POST", "/admin/managers/keys", wrong)
            .await;
        assert_eq!(status, 422, "{field}: {body}");
    }
}

#[tokio::test]
async fn a_managed_app_answers_an_administrator_with_a_code_and_its_names() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[harbour("1.0.0")]);
    world.subscribe(&shelf).await;
    world.take_offer(HARBOUR).await;
    let key = world
        .manager_key("terraform-prod", &EVERYTHING, json!({}))
        .await;
    world.taken_by(&key, Owned::App(HARBOUR)).await;
    world.taken_by(&key, Owned::Source(REGISTRY)).await;

    let trust = format!("/admin/store/registries/{REGISTRY}/component-trust");
    let settings = format!("/admin/plugins/{HARBOUR}/component-settings");
    let secrets = format!("/admin/plugins/{HARBOUR}/component-secrets");
    let enabled = format!("/admin/apps/{HARBOUR}/enabled");
    let app = format!("/admin/apps/{HARBOUR}");
    let server = json!({"need": "a", "host": "a.example.org", "port": 443, "inNetwork": false});
    let servers = format!("/admin/plugins/{HARBOUR}/component-servers");
    for (method, path, body) in [
        ("PUT", &enabled, json!({"enabled": false})),
        ("PUT", &settings, json!({"values": {"days": 3}})),
        (
            "PUT",
            &secrets,
            json!({"name": "a", "value": null, "host": null}),
        ),
        ("PUT", &servers, server),
        ("DELETE", &app, json!({})),
        ("PUT", &trust, json!({"trusted": false})),
    ] {
        world
            .visit_as_page(method, path, body)
            .await
            .assert_invalid(&["app"])
            .assert_invalid_messages(&[("management", "managed"), ("manager", "terraform-prod")]);
    }

    let emergency = format!("/admin/apps/{HARBOUR}/emergency");
    let withdraw = json!({"reason": "sends to wrong people", "withdraw": {"kind": "app"}});
    let (status, body) = world.admin_send("POST", &emergency, withdraw).await;
    assert_eq!(status, 302, "{body}");
    let (status, _) = world.admin_send("DELETE", &emergency, json!({})).await;
    assert_eq!(status, 302);
    let management = format!("/admin/apps/{HARBOUR}/management");
    let (status, _) = world.admin_send("DELETE", &management, json!({})).await;
    assert_eq!(status, 302);
    let back = json!({"manager": "terraform-prod"});
    let (status, _) = world.admin_send("PUT", &management, back.clone()).await;
    assert_eq!(status, 302);
    let (status, _) = world.admin_send("PUT", &management, back.clone()).await;
    assert_eq!(status, 404);
    let management = format!("/admin/store/registries/{REGISTRY}/management");
    let (status, _) = world.admin_send("DELETE", &management, json!({})).await;
    assert_eq!(status, 302);
    let (status, _) = world.admin_send("PUT", &management, back).await;
    assert_eq!(status, 302);
    let (status, body) = world
        .admin_send("PUT", &settings, json!({"values": {"days": 3}}))
        .await;
    assert_eq!(status, 302, "{body}");
}

#[tokio::test]
async fn an_administration_closed_to_the_outside_is_closed_to_keys_too() {
    let world = World::new().await;
    let key = world
        .manager_key("terraform-prod", &["apps:read"], json!({}))
        .await;
    let zones = json!({"zones": [
        {"id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public"},
        {"id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"], "proxyHeaderValue": "admin"},
    ]});
    let (status, body) = world.admin_send("PUT", "/admin/network/zones", zones).await;
    assert_eq!(status, 302, "{body}");
    let policies = json!({"policies": [{
        "targetKind": "app", "targetId": "admin", "minZoneId": "admin", "outsideUi": "lock",
        "maskMetadata": true, "allowCrossZoneWriteOnly": false,
    }]});
    let (status, body) = world
        .admin_send("PUT", "/admin/network/policies", policies)
        .await;
    assert_eq!(status, 302, "{body}");

    let outside = world
        .app
        .get("/manage/v1/key")
        .header("x-acloud-zone", "public")
        .header("authorization", format!("Bearer {key}"))
        .await;

    assert_eq!(outside.status(), 403, "{}", outside.text());
    assert_eq!(world.ask(&key, "/manage/v1/key").await.0, 200);
}

#[tokio::test]
async fn the_page_of_the_keys_lists_them_and_the_stops_of_removed_apps() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[harbour("1.0.0")]);
    world.subscribe(&shelf).await;
    world.take_offer(HARBOUR).await;
    let key = world
        .manager_key("terraform-prod", &["apps:read"], json!({}))
        .await;
    let emergency = format!("/admin/apps/{HARBOUR}/emergency");
    let stop = json!({"reason": "it wrote too much", "withdraw": {"kind": "app"}});
    world.admin_send("POST", &emergency, stop).await;
    let before = world.page_of_keys().await;
    world
        .admin_send("DELETE", &format!("/admin/apps/{HARBOUR}"), json!({}))
        .await;

    let page = world.page_of_keys().await;

    assert_eq!(before["stops"], json!([]));
    assert_eq!(before["apps"][0]["id"], HARBOUR);
    let [manager] = page["managers"].as_array().expect("a list").as_slice() else {
        panic!("{page}");
    };
    assert_eq!(manager["id"], "terraform-prod");
    assert_eq!(manager["keys"][0]["state"], "valid");
    assert_eq!(manager["keys"][0]["abilities"], json!(["apps:read"]));
    assert!(!page.to_string().contains(&key));
    let left = &page["stops"][0];
    assert_eq!(left["app"], HARBOUR);
    assert_eq!(left["stop"]["why"], "it wrote too much");
    assert_eq!(left["stop"]["isWholeApp"], true);
    let (status, _) = world.admin_send("DELETE", &emergency, json!({})).await;
    assert!(status < 400, "{status}");
    assert_eq!(world.page_of_keys().await["stops"], json!([]));
}

#[tokio::test]
async fn what_an_administrator_took_from_a_program_is_listed_until_it_is_allowed_again() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[harbour("1.0.0")]);
    world.subscribe(&shelf).await;
    world.take_offer(HARBOUR).await;
    let key = world
        .manager_key("terraform-prod", &EVERYTHING, json!({}))
        .await;
    let taken = json!({ "set": "main", "sources": [], "apps": [HARBOUR] });
    let (status, answer) = world.tell(&key, "/manage/v1/adopt", taken).await;
    assert_eq!(status, 204, "{answer}");
    let management = format!("/admin/apps/{HARBOUR}/management");
    world.admin_send("DELETE", &management, json!({})).await;
    let emergency = format!("/admin/apps/{HARBOUR}/emergency");
    let stop = json!({"reason": "it wrote too much", "withdraw": {"kind": "app"}});
    world.admin_send("POST", &emergency, stop).await;
    let removal = format!("/admin/apps/{HARBOUR}");
    let (status, body) = world.admin_send("DELETE", &removal, json!({})).await;
    assert!(status < 400, "{status} {body}");

    let page = world.page_of_keys().await;

    assert_eq!(page["apps"], json!([]));
    let ended = &page["ended"][0];
    assert_eq!(ended["name"], page["stops"][0]["name"]);
    assert_eq!(ended["id"], HARBOUR, "{page}");
    assert_eq!(ended["manager"], "terraform-prod");
    assert_eq!(ended["kind"], "app");
    let manager = json!({ "manager": "terraform-prod" });
    let (status, _) = world.admin_send("PUT", &management, manager).await;
    assert!(status < 400, "{status}");
    assert_eq!(world.page_of_keys().await["ended"], json!([]));
}

#[tokio::test]
async fn a_pool_taken_from_a_program_is_listed_until_it_is_allowed_again() {
    let world = World::new().await;
    let abilities = ["apps:read", "apps:write", "pools:write"];
    let key = world.manager_key("terraform-prod", &abilities, json!({}));
    let key = key.await;
    let wanted = json!({ "set": "main", "pools": { "talk": { "servers": 1 } } });
    world.applied(&key, &wanted).await;
    let page = world.page_of_keys().await;
    let talk = json!([{ "id": "talk", "name": "talk" }]);
    assert_eq!(page["managers"][0]["pools"], talk, "{page}");
    let all = "/admin/managers/terraform-prod/management";
    world.admin_send("DELETE", all, json!({})).await;

    let page = world.page_of_keys().await;
    let ended = &page["ended"][0];
    assert_eq!(
        (&ended["kind"], &ended["id"]),
        (&json!("pool"), &json!("talk"))
    );
    let refused = world.wrong(&key, &wanted).await;
    let says = "The pool talk was not made by this file. Take it in first with adopt.";
    assert_eq!(refused, [says]);
    let taken = json!({ "set": "main", "pools": ["talk"] });
    let (status, answer) = world.tell(&key, "/manage/v1/adopt", taken.clone()).await;
    let code = &answer["code"];
    assert_eq!((status, code), (409, &json!("needs_allowance")), "{answer}");

    let manager = json!({ "manager": "terraform-prod" });
    let allowed = world.admin_send("PUT", "/admin/pools/talk/management", manager);
    assert!(allowed.await.0 < 400);
    assert_eq!(world.page_of_keys().await["ended"], json!([]));
    let (status, answer) = world.tell(&key, "/manage/v1/adopt", taken).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(world.planned(&key, &wanted).await["isChanging"], false);
}

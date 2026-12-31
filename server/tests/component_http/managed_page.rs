use acloud_apps::management::Owned;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::managed::{EVERYTHING, harbour};
use crate::component_http::store_world::Shelf;
use crate::component_http::world::World;

const EMERGENCY: &str = "/admin/apps/harbour/emergency";
const MANAGEMENT: &str = "/admin/apps/harbour/management";

impl World {
    async fn page_of_harbour(&self) -> Value {
        let page = self
            .app
            .get("/admin/apps/harbour")
            .acting_as(&self.admin)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .await;
        let page = serde_json::to_value(page.assert_inertia().page()).expect("a page");
        page["props"]["app"].clone()
    }

    async fn done(&self, method: &str, path: &str, body: Value) {
        let (status, body) = self.admin_send(method, path, body).await;
        assert_eq!(status, 302, "{method} {path}: {body}");
    }
}

#[tokio::test]
async fn the_page_of_an_app_says_who_manages_it_and_both_ways_out() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[harbour("1.0.0")]);
    world.subscribe(&shelf).await;
    world.take_offer("harbour").await;
    let free = json!({ "managed": null, "stop": null, "ended": [] });
    assert_eq!(world.page_of_harbour().await["management"], free);
    let key = world.manager_key("terraform-prod", &EVERYTHING, json!({}));
    let key = key.await;
    world.taken_by(&key, Owned::App("harbour")).await;

    let page = world.page_of_harbour().await;
    let managed = &page["management"]["managed"];
    assert_eq!(managed["manager"], "terraform-prod", "{page}");
    assert_eq!(managed["hasKey"], true);
    assert!(managed["lastSeenAt"].is_i64(), "{managed}");

    let config =
        json!({ "kind": "permission", "capability": "acloud:platform/config", "resource": null });
    let withdraw = json!({ "reason": "reads too much", "withdraw": config });
    world.done("POST", EMERGENCY, withdraw).await;
    let page = world.page_of_harbour().await;
    let stop = &page["management"]["stop"];
    assert_eq!(
        (&stop["what"], &stop["isWholeApp"]),
        (&json!("acloud:platform/config"), &json!(false))
    );
    assert_eq!(
        page["turnedOff"][0]["refusal"]["subject"],
        "acloud:platform/config"
    );

    world.done("DELETE", EMERGENCY, json!({})).await;
    world.done("DELETE", MANAGEMENT, json!({})).await;
    let page = world.page_of_harbour().await;
    let ended = json!({ "managed": null, "stop": null, "ended": ["terraform-prod"] });
    assert_eq!(page["management"], ended);
}

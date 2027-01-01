use acloud_apps::{Brought, PluginRegistry, begin_run, bring_in, give_up_runs};
use acloud_core::Cloud;
use acloud_core::iam::By;
use serde_json::{Value, json};

use crate::component_http::file_limits::{Bench, MILL, app, grinding};
use crate::component_http::managed::EVERYTHING;
use crate::component_http::store_world::REGISTRY;
use crate::component_http::world::World;

const DEAD: &str = "server-dead";

impl World {
    pub async fn stuck(&self, manager: &str, set: &str) {
        let cloud = self.app.resolve::<Cloud>().await;
        let mut tx = cloud.base.begin();
        let at = (manager, set, "server-alive");
        let run = begin_run(&mut tx, at, &Brought::default(), &By::System("test")).await;
        run.expect("a run");
        tx.commit().await.expect("committed");
    }
}

impl Bench {
    async fn dies_half_way(&self) {
        let cloud = self.world.app.resolve::<Cloud>().await;
        let by = By::System("test");
        let source = PluginRegistry {
            id: REGISTRY.to_owned(),
            name: "Fixtures".to_owned(),
            url: format!("{}/index.json", self.shelf.url),
            public_key_ed25519: self.shelf.key(),
            enabled: true,
            etag: String::new(),
            cached_index_json: json!({}),
            synced_at: None,
            sync_error: String::new(),
        };
        let mut tx = cloud.base.begin();
        let (sources, trusted) = ([source], [REGISTRY.to_owned()]);
        let brought = bring_in(&mut tx, (&sources, &trusted), &by).await;
        let brought = brought.expect("brought in");
        let run = begin_run(&mut tx, ("home", "home", DEAD), &brought, &by).await;
        run.expect("a run");
        tx.commit().await.expect("committed");
    }

    async fn another_server_takes_over(&self) -> usize {
        let cloud = self.world.app.resolve::<Cloud>().await;
        let gone = [DEAD.to_owned()];
        let given_up = give_up_runs(&cloud.base, &gone, &By::System("test")).await;
        let given_up = given_up.expect("given up");
        assert!(given_up.failed.is_empty(), "{given_up:?}");
        given_up.undone
    }
}

fn notes(plan: &Value) -> String {
    plan["notes"].to_string()
}

#[tokio::test]
async fn what_a_dead_server_left_half_way_is_undone_and_told_by_any_other() {
    let bench = Bench::open(&[grinding(MILL)]).await;
    let before = bench.sources().await;
    bench.dies_half_way().await;
    let other = bench
        .world
        .manager_key("home", &EVERYTHING, json!({}))
        .await;
    let empty = json!({ "set": "home", "apps": {} });

    let plan = bench.world.planned(&other, &empty).await;
    assert!(notes(&plan).contains("is running"), "{plan}");
    let body = json!({ "wanted": empty, "seen": plan["seen"] });
    let (status, answer) = bench.world.tell(&other, "/manage/v1/apply", body).await;
    assert_eq!((status, &answer["code"]), (409, &json!("busy")), "{answer}");

    assert_eq!(bench.another_server_takes_over().await, 1);
    assert_eq!(bench.another_server_takes_over().await, 0);
    assert_eq!(bench.sources().await, before);

    let file = bench.file(&json!({ MILL: app() }));
    let plan = bench.world.planned(&other, &file).await;
    assert!(notes(&plan).contains("stopped half way"), "{plan}");
    assert!(notes(&plan).contains(REGISTRY), "{plan}");
    bench.world.applied(&other, &file).await;
    let plan = bench.world.planned(&other, &file).await;
    assert_eq!(plan["notes"], json!([]), "{plan}");
}

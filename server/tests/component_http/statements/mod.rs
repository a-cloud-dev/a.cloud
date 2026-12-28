use std::collections::BTreeMap;
use std::io::Write;
use std::time::Duration;

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_base::rights::WITHDRAWN_WITHIN;
use acloud_core::Cloud;
use acloud_platform::SearchIndex;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::{Database, World};
use crate::support;

mod crowded;
mod files;
mod kinds;
mod pages;
mod plans;
mod proxy;
mod searches;
mod store;
mod withdrawn;

use kinds::Counts;
use proxy::Proxy;

const PLUGIN: &str = "measured";
const ITEMS: &[u8] = include_bytes!("../../fixtures/components/sql/measured_items.sql");
const LONGER_THAN_EVERY_CACHE: Duration = Duration::from_millis(5300);
const UNTIL_THE_CLOCK_KNOWS_EVERY_CHANGE: Duration = WITHDRAWN_WITHIN;
const PAGE: &str = r#"{"name":"Measured","icon":"folder","nav":[]}"#;
const SCOPES: &str = r#""acloud:platform/identity", "acloud:platform/authorization",
    "acloud:platform/sql", "acloud:platform/config", "acloud:platform/search",
    "acloud:platform/files""#;
const SECTIONS: &str = "[config.instance.greeting]\ntype = \"text\"\ndefault = \"hello\"\n\
    [[resources]]\nkind = \"item\"\nactions = [\"share\", \"edit\"]\nto_see = \"edit\"\n";

struct Counted {
    world: World,
    proxy: Proxy,
    shelf: Option<Shelf>,
}

async fn behind_a_proxy() -> (World, Proxy) {
    let mut database = Database::new().await;
    let (proxy, url) = Proxy::before(&database.url).await;
    database.url = url;
    (World::on(database, &[]).await, proxy)
}

fn measured() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Measured);
    release.scopes = SCOPES;
    release.sections = SECTIONS;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
        .assets
        .push(("migrations/0001_items.sql", ITEMS.to_vec()));
    release
}

impl Counted {
    async fn with_the_app() -> Self {
        let (world, proxy) = behind_a_proxy().await;
        let shelf = Shelf::open().await;
        shelf.publish(&[measured()]);
        world.subscribe(&shelf).await;
        world.take_offer(PLUGIN).await;
        Self {
            world,
            proxy,
            shelf: Some(shelf),
        }
    }

    async fn get(&self, account: &Account, path: &str, headers: &[(&str, &str)]) -> String {
        let mut request = self
            .world
            .app
            .get(path)
            .acting_as(account)
            .header("x-acloud-zone", "admin");
        for (name, value) in headers {
            request = request.header(name, *value);
        }
        let response = request.await;
        response.assert_ok();
        response.text()
    }

    async fn count(&self, path: &str, headers: &[(&str, &str)], expected: &str) -> Counts {
        self.count_for(&self.world.member, path, (headers, expected))
            .await
    }

    async fn count_for(
        &self,
        account: &Account,
        path: &str,
        (headers, expected): (&[(&str, &str)], &str),
    ) -> Counts {
        tokio::time::sleep(UNTIL_THE_CLOCK_KNOWS_EVERY_CHANGE).await;
        self.get(account, path, headers).await;
        let account = &support::as_stored(&self.world.app, account).await;
        tokio::time::sleep(LONGER_THAN_EVERY_CACHE).await;
        self.proxy.quiet().await;
        self.proxy.take();
        let begun = std::time::Instant::now();
        let answer = self.get(account, path, headers).await;
        let taken = begun.elapsed();
        self.proxy.quiet().await;
        let counts = Counts::of(&self.proxy.take());
        assert!(answer.contains(expected), "{path}: {answer}");
        writeln!(std::io::stdout(), "{path}\n{counts}  in {taken:?}").expect("the table");
        counts
    }

    async fn call(&self, path: &str, expected: &str) -> Counts {
        let path = format!("{path}?call");
        self.count(&path, &[("x-plugin-call", "1")], expected).await
    }

    async fn seed(&self) {
        let response = self
            .world
            .app
            .post(format!("/apps/{PLUGIN}/seed?call"))
            .acting_as(&self.world.member)
            .header("x-acloud-zone", "admin")
            .header("x-plugin-call", "1")
            .header("content-type", "application/json")
            .json(json!({}))
            .await;
        response.assert_ok();
        let cloud = self.world.app.resolve::<Cloud>().await;
        SearchIndex::new(cloud.known_rights.clone())
            .take_in(DEFAULT_COMPONENT_SCOPE)
            .await
            .expect("the entries of the app");
        cloud.search.index_now().await.expect("the index");
    }
}

pub type Bounds = BTreeMap<&'static str, usize>;

fn bounds(entries: &[(&'static str, usize)]) -> Bounds {
    entries.iter().copied().collect()
}

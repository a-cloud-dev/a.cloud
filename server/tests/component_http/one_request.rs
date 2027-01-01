use std::time::Duration;

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_engine::{Answer, Engine, Flight, HttpRequest};
use acloud_runtime::{Caller, Identity, Scope, TenantId, Zone};
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::clock::mute;
use crate::component_http::fixtures::Fixture;
use crate::component_http::world::{Digests, FRONT, TAIL, World};

const LONGER_THAN_IT_KEEPS: Duration = Duration::from_millis(1100);
const BEFORE: &str = "front>middle>tail:lamp";
const AFTER: &str = "front>middle>tail2:lamp";

async fn lamp(server: &Application, request: &Flight, person: &Account) -> Option<String> {
    let caller = Caller {
        scope: Scope::new(DEFAULT_COMPONENT_SCOPE),
        tenant: TenantId::new(DEFAULT_COMPONENT_SCOPE),
        zone: Zone::new("admin"),
        identity: Identity::User(person.user.id.to_string().into()),
        read_only: false,
        is_guest: false,
        address: None,
        by_hand: None,
        agent_key: None,
        is_unattended: false,
    };
    let asked = HttpRequest {
        method: "get",
        path: "/lamp".to_owned(),
        query: String::new(),
        headers: Vec::new(),
        body: Default::default(),
    };
    let answer = server.scope(async || request.handle_http(FRONT, caller, asked).await);
    let reply = answer.await.ok()?;
    match reply.body {
        Answer::Bytes(bytes) if reply.status == 200 => String::from_utf8(bytes).ok(),
        _ => None,
    }
}

struct Long {
    world: World,
    digests: Digests,
    other_server: Application,
    request: Flight,
}

async fn begun() -> Long {
    let (world, digests) = World::serving().await;
    mute(&world.app).await;
    let other_server = world.database.process().await;
    let engine = other_server.resolve::<Engine>().await;
    let request = engine.flight().await.expect("the engine runs");
    assert_eq!(
        lamp(&other_server, &request, &world.member)
            .await
            .as_deref(),
        Some(BEFORE)
    );
    Long {
        world,
        digests,
        other_server,
        request,
    }
}

impl Long {
    async fn goes_on(self) -> Option<String> {
        let answer = lamp(&self.other_server, &self.request, &self.world.member).await;
        drop(self.request);
        app::testing::stop_component_runtime(&self.other_server)
            .await
            .expect("stop the other server");
        answer
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_request_notices_an_update_made_on_another_server_after_a_second() {
    let long = begun().await;
    let next = Digests {
        tail: long
            .world
            .install(TAIL, "1.0.1", Fixture::UpgradedTail)
            .await,
        ..long.digests.clone()
    };
    long.world.approve_chain(&next).await;
    let (status, body) = long.world.activate(&next).await;
    assert_eq!(status, 302, "{body}");

    tokio::time::sleep(LONGER_THAN_IT_KEEPS).await;
    assert_eq!(long.goes_on().await.as_deref(), Some(AFTER));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_request_notices_an_app_switched_off_on_another_server_at_once() {
    let long = begun().await;
    let desired = format!("/admin/apps/{FRONT}/enabled");
    let (status, body) = long
        .world
        .admin_send("PUT", &desired, json!({ "enabled": false }))
        .await;
    assert_eq!(status, 302, "{body}");

    assert_eq!(long.goes_on().await, None);
}

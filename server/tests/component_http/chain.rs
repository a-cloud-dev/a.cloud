use acloud_core::Cloud;
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind};
use laravel::testing::prelude::*;

use crate::component_http::world::{
    self, FRONT, MIDDLE, MIDDLE_INTERFACE, TAIL, TAIL_INTERFACE, World,
};

const CHAIN: &str = "front>middle>tail:lamp";

async fn restrict(world: &World, plugin: &str) {
    let cloud = world.app.resolve::<Cloud>().await;
    let snapshot = cloud.access.snapshot().await.expect("snapshot");
    let mut policies: Vec<_> = snapshot.policies.values().cloned().collect();
    policies.push(ExposurePolicy {
        target_kind: TargetKind::Plugin,
        target_id: plugin.to_owned(),
        min_zone_id: "admin".to_owned(),
        outside_ui: OutsideUi::Lock,
        mask_metadata: true,
        allow_cross_zone_write_only: false,
    });
    cloud
        .access
        .save_policies(&policies)
        .await
        .expect("policies");
}

async fn call_from(world: &World, zone: &str) -> u16 {
    world
        .app
        .get(format!("/plugins/{FRONT}/api/lamp"))
        .acting_as(&world.member)
        .header("x-acloud-zone", zone)
        .header("accept", "application/json")
        .await
        .status()
        .as_u16()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_normal_user_calls_an_unknown_interface_chain_over_http() {
    let (world, _) = World::serving().await;

    assert_eq!(world.call("lamp").await, (200, CHAIN.to_owned()));
    let anonymous = world
        .app
        .get(format!("/plugins/{FRONT}/api/lamp"))
        .header("accept", "application/json")
        .await;
    assert_eq!(anonymous.status().as_u16(), 401);
    let other = world
        .app
        .get(format!("/plugins/{MIDDLE}/api/lamp"))
        .acting_as(&world.member)
        .header("accept", "application/json")
        .await;
    assert_eq!(other.status().as_u16(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_approval_prevents_activation() {
    let (world, digests) = World::installed().await;
    world
        .approval(
            (FRONT, &digests.front),
            MIDDLE_INTERFACE,
            (MIDDLE, &digests.middle),
            true,
        )
        .await;

    let (status, body) = world.activate(&digests).await;

    assert_eq!(status, 422, "{body}");
    assert_eq!(world.call("lamp").await.0, 503);
}

#[tokio::test(flavor = "multi_thread")]
async fn revoking_an_edge_takes_effect_on_the_next_hop() {
    let (world, digests) = World::serving().await;
    assert_eq!(world.call("lamp").await.0, 200);

    world
        .approval(
            (MIDDLE, &digests.middle),
            TAIL_INTERFACE,
            (TAIL, &digests.tail),
            false,
        )
        .await;

    let (status, body) = world.call("lamp").await;
    assert_eq!(status, 403, "{body}");
    assert!(!body.contains("tail"), "{body}");
    let denial = world.audited("component.deny").await;
    assert_eq!(denial, MIDDLE);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_plugin_is_not_called() {
    let (world, _) = World::serving().await;
    let desired = format!("/admin/plugins/{TAIL}/component-desired");

    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": false }))
        .await;

    assert_eq!(status, 302, "{body}");
    let (status, body) = world.call("lamp").await;
    assert!(matches!(status, 403 | 503), "{status} {body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn network_zones_restrict_the_entry_and_every_hop() {
    for restricted in [FRONT, TAIL] {
        let (world, _) = World::serving().await;
        restrict(&world, restricted).await;

        assert_eq!(call_from(&world, "public").await, 403, "{restricted}");
        assert_eq!(call_from(&world, "admin").await, 200, "{restricted}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_in_a_retained_generation_cannot_be_removed() {
    let (world, _) = World::serving().await;

    let (status, body) = world
        .admin_send("DELETE", &format!("/admin/plugins/{TAIL}"), json!({}))
        .await;

    assert_eq!(status, 409, "{body}");
    assert!(body.contains("retained component generation"), "{body}");
    assert_eq!(world::call(&world.app, &world.member, "lamp").await.0, 200);
}

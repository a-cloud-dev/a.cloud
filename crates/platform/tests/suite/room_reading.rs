use acloud_core::capabilities::RoomRights;
use acloud_core::capabilities::authorization::room_rights;
use acloud_rights::resources::Watcher;

use crate::guest::guest;
use crate::harness::{Env, NOTES};
use crate::rights_rules::deny;

async fn room(env: &Env) -> RoomRights {
    let watcher = Watcher {
        tenant: "main",
        plugin: NOTES,
        user: env.bob,
    };
    let digest = blake3::hash(guest()).to_hex().to_string();
    room_rights(&env.capabilities.resources, watcher, &digest, ("page", "p"))
        .await
        .unwrap()
}

async fn shared_with_bob(actions: &str) -> Env {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    env.notes(&[
        &["register", "page", "p"],
        &["grant", "page", "p", &bob, actions],
    ])
    .await;
    env
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_against_reading_closes_the_room_also_for_who_may_write() {
    let env = shared_with_bob("read,write").await;
    let open = room(&env).await;
    assert!(open.read && open.write, "{open:?}");

    deny(&env, env.bob, "read").await;

    assert_eq!(room(&env).await, RoomRights::default());
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_without_reading_does_not_exist_in_a_room() {
    let env = shared_with_bob("write").await;

    assert_eq!(room(&env).await, RoomRights::default());
}

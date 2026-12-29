use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::plugin_store::old_share;
use acloud_core::users::deletion::Fate;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::platform::{SCHEMA, add, release, served};
use crate::component_http::world::World;
use crate::support;

async fn listed(world: &World) -> Value {
    let page = world
        .app
        .get("/admin/users")
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .header("accept-language", "en")
        .await;
    page.assert_ok()
        .assert_inertia()
        .prop("unmanaged")
        .expect("the list")
        .clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_clean_up_leaves_only_shared_things_of_a_gone_person_and_an_administrator_hands_them_over()
 {
    let world = World::new().await;
    let digest = release(&world, "1.0.0", "", &[SCHEMA]).await;
    served(&world, &digest, &[SCHEMA]).await;
    let carol = support::member(&world.app, "carol", false).await.user;
    let cloud = world.app.resolve::<Cloud>().await;
    let (_, own) = add(&world, "own").await;
    let (_, lent) = add(&world, "lent").await;
    let of = Some(carol.id);
    old_share(&cloud.db, "notes", ("note", &lent), of, &["edit"])
        .await
        .expect("shared");
    assert_eq!(listed(&world).await, json!([]));

    let by = By::System("test");
    let gone = world.member.user.id;
    let users = &cloud.users;
    users.remove(&by, gone, Fate::Keep, 30).await.expect("away");
    users.purge(&by, gone).await.expect("gone");
    world.app.tick("plugin-work").await.expect("told");
    world.app.tick("sweep-storage").await.expect("swept");

    let shown = listed(&world).await;
    assert_eq!(shown.as_array().map(Vec::len), Some(1), "{own}: {shown}");
    let expected = json!([
        shown[0]["resource"],
        shown[0]["kind"],
        shown[0]["sharedWith"]
    ]);
    assert_eq!(expected, json!([lent, "note", [carol.display_name]]));

    let manager = format!("/admin/iam/plugin-resources/{}/manager", shown[0]["id"]);
    let named = json!({"kind": "user", "id": carol.id});
    assert_eq!(world.admin_send("PUT", &manager, named).await.0, 302);
    assert_eq!(listed(&world).await, json!([]));
}

use acloud_base::Ask;
use acloud_base::audit::{Filter, search};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::plugin_fill::leave_to_administrators;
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
    acloud_core::testing::leaving::erase(users, gone)
        .await
        .expect("gone");
    world.app.tick("plugin-work").await.expect("told");
    world.app.tick("sweep-storage").await.expect("swept");

    let shown = listed(&world).await;
    assert_eq!(shown.as_array().map(Vec::len), Some(1), "{own}: {shown}");
    let expected = json!([shown[0]["number"], shown[0]["sharedWith"]]);
    assert_eq!(expected, json!([lent, [carol.display_name]]));

    let manager = format!("/admin/iam/plugin-resources/{}/manager", shown[0]["id"]);
    let named = json!({"kind": "user", "id": carol.id});
    assert_eq!(world.admin_send("PUT", &manager, named).await.0, 302);
    assert_eq!(listed(&world).await, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_deletes_what_an_app_left_and_nobody_else_does() {
    let world = World::new().await;
    let digest = release(&world, "1.0.0", "", &[SCHEMA]).await;
    served(&world, &digest, &[SCHEMA]).await;
    let carol = support::member(&world.app, "carol", false).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let (_, own) = add(&world, "own").await;
    let by = By::System("test");
    let gone = world.member.user.id;
    let users = &cloud.users;
    users.remove(&by, gone, Fate::Keep, 30).await.expect("away");
    acloud_core::testing::leaving::erase(users, gone)
        .await
        .expect("gone");
    leave_to_administrators(&cloud.db, &own, "anna@example.org", 2048)
        .await
        .expect("left");

    let shown = listed(&world).await;
    let left = json!({"name": "anna@example.org", "size": 2048, "at": 1_700_000_000,
        "state": "undecided", "delay": null, "mayBeDone": false});
    assert_eq!(shown[0]["left"], left);
    assert_eq!(shown[0]["number"], json!(null));

    let route = format!("/admin/iam/plugin-resources/{}", shown[0]["id"]);
    let by_carol = world.app.delete(&route).acting_as(&carol).await;
    by_carol.assert_forbidden();
    assert_eq!(world.admin_send("DELETE", &route, json!({})).await.0, 302);
    let decided = listed(&world).await;
    assert_eq!(decided[0]["left"]["state"], "deleting");
    let named = json!({"kind": "user", "id": carol.user.id});
    let manager = format!("{route}/manager");
    assert_eq!(world.admin_send("PUT", &manager, named).await.0, 422);
    let decision = format!("{route}/decision");
    let by_carol = world.app.delete(&decision).acting_as(&carol).await;
    by_carol.assert_forbidden();
    let taken = world.admin_send("DELETE", &decision, json!({})).await;
    assert_eq!(taken.0, 302);
    let open = listed(&world).await;
    assert_eq!(open[0]["left"]["state"], "undecided");
    let mut c = cloud.connection().await.expect("a connection");
    for action in ["delete", "take_back"] {
        let filter = Filter {
            action: Some(format!("admin.plugin_resource.{action}")),
            outcome: Some("ok".to_owned()),
            ..Filter::default()
        };
        let trail = search(&mut c, &filter, &Ask::first(9)).await.expect("read");
        assert_eq!(trail.items[0].object_label, "notes: anna@example.org");
    }
}

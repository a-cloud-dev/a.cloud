use acloud_core::Error;
use acloud_core::collections::{Grantee, Role, home_uri};
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::collections::card;
use crate::common::{World, user, world};

struct Setup {
    world: World,
    alice: i64,
    bob: i64,
    shared: String,
}

async fn setup(db: PgPool, role: Role) -> Setup {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let bob = user(&world, "bob").await;
    let collections = &world.cloud.collections;
    let eva = card("c1", "Eva Berg", "eva@example.org");
    collections
        .put(alice, "contacts", "c1.vcf", &eva, Condition::None)
        .await
        .unwrap();
    collections
        .share_with_user(alice, "contacts", bob, role)
        .await
        .unwrap();
    Setup {
        world,
        alice,
        bob,
        shared: home_uri("contacts", "alice"),
    }
}

#[sqlx::test]
async fn a_viewer_reads_an_editor_writes_and_access_ends_with_the_share(db: PgPool) {
    let setup = setup(db, Role::View).await;
    let collections = &setup.world.cloud.collections;
    let viewer = collections.access(setup.bob, &setup.shared).await.unwrap();
    assert_eq!((viewer.owner_id, viewer.role), (setup.alice, Role::View));
    let grants = viewer.grants;
    assert_eq!(
        (grants.details, grants.write, grants.manage),
        (true, false, false)
    );
    collections
        .share_with_user(setup.alice, "contacts", setup.bob, Role::Edit)
        .await
        .unwrap();
    let editor = collections.access(setup.bob, &setup.shared).await.unwrap();
    assert!(editor.grants.write && !editor.grants.manage);
    let shares = collections
        .shares_of(setup.alice, "contacts")
        .await
        .unwrap();

    collections
        .unshare(setup.alice, shares[0].id)
        .await
        .unwrap();

    assert!(matches!(
        collections.access(setup.bob, &setup.shared).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn groups_roles_leaving_and_removed_people_are_handled(db: PgPool) {
    let setup = setup(db, Role::View).await;
    let collections = &setup.world.cloud.collections;
    let carol = user(&setup.world, "carol").await;
    let mallory = user(&setup.world, "mallory").await;
    let group = setup.world.cloud.groups.create("team").await.unwrap();
    setup
        .world
        .cloud
        .groups
        .set_members(group.id, &[carol, setup.bob])
        .await
        .unwrap();
    collections
        .share_with_group(setup.alice, "contacts", group.id, Role::Edit)
        .await
        .unwrap();
    assert_eq!(
        collections
            .access(setup.bob, &setup.shared)
            .await
            .unwrap()
            .role,
        Role::Edit,
        "the better of the direct and the group role"
    );
    let for_carol = home_uri("contacts", "alice");
    assert_eq!(
        collections.access(carol, &for_carol).await.unwrap().role,
        Role::Edit
    );
    assert!(matches!(
        collections.access(mallory, &for_carol).await,
        Err(Error::NotFound)
    ));
    assert!(
        matches!(
            collections.shares_of(carol, &for_carol).await,
            Err(Error::Forbidden)
        ),
        "editors do not see who else has access"
    );
    assert!(matches!(
        collections
            .share_with_user(carol, &for_carol, mallory, Role::View)
            .await,
        Err(Error::Forbidden)
    ));
    collections
        .share_with_user(setup.alice, "contacts", carol, Role::Manage)
        .await
        .unwrap();
    assert!(
        matches!(
            collections
                .share_with_user(carol, &for_carol, mallory, Role::Manage)
                .await,
            Err(Error::Forbidden)
        ),
        "only the owner grants manage"
    );
    collections
        .share_with_user(carol, &for_carol, mallory, Role::View)
        .await
        .unwrap();
    assert!(
        collections
            .share_with_user(setup.alice, "contacts", setup.alice, Role::View)
            .await
            .is_err(),
        "not with the owner"
    );
    collections.leave(mallory, &for_carol).await.unwrap();
    assert!(collections.access(mallory, &for_carol).await.is_err());
    setup.world.cloud.groups.delete(group.id).await.unwrap();
    assert_eq!(
        collections
            .access(setup.bob, &setup.shared)
            .await
            .unwrap()
            .role,
        Role::View,
        "the group share went with the group"
    );
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(setup.bob)
        .execute(&setup.world.db)
        .await
        .unwrap();
    let left = collections
        .shares_of(setup.alice, "contacts")
        .await
        .unwrap();
    assert!(
        left.iter()
            .all(|entry| !matches!(entry.grantee, Grantee::User { id, .. } if id == setup.bob))
    );
}

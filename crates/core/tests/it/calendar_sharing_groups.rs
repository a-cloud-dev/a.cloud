use acloud_core::Error;
use acloud_core::collections::{Kind, Role, home_uri};
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::calendar_sharing::setup;
use crate::common::user;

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
        .share_with_group(
            setup.alice,
            Kind::Calendar,
            "personal",
            group.id,
            Role::Edit,
        )
        .await
        .unwrap();
    assert_eq!(
        collections
            .access(setup.bob, Kind::Calendar, &setup.shared)
            .await
            .unwrap()
            .role,
        Role::Edit,
        "the better of the direct and the group role"
    );
    let for_carol = home_uri("personal", "alice");
    assert_eq!(
        collections
            .access(carol, Kind::Calendar, &for_carol)
            .await
            .unwrap()
            .role,
        Role::Edit
    );
    assert!(matches!(
        collections
            .access(mallory, Kind::Calendar, &for_carol)
            .await,
        Err(Error::NotFound)
    ));
    assert!(
        matches!(
            collections
                .shares_of(carol, Kind::Calendar, &for_carol)
                .await,
            Err(Error::Forbidden)
        ),
        "editors do not see who else has access"
    );
    assert!(matches!(
        collections
            .share_with_user(carol, Kind::Calendar, &for_carol, mallory, Role::View)
            .await,
        Err(Error::Forbidden)
    ));
    collections
        .share_with_user(setup.alice, Kind::Calendar, "personal", carol, Role::Manage)
        .await
        .unwrap();
    assert!(
        matches!(
            collections
                .share_with_user(carol, Kind::Calendar, &for_carol, mallory, Role::Manage)
                .await,
            Err(Error::Forbidden)
        ),
        "only the owner grants manage"
    );
    let id = collections
        .share_with_user(carol, Kind::Calendar, &for_carol, mallory, Role::View)
        .await
        .unwrap();
    assert!(matches!(
        collections.set_share_role(carol, id, Role::Manage).await,
        Err(Error::Forbidden)
    ));
    collections
        .set_share_role(carol, id, Role::Edit)
        .await
        .unwrap();
    assert!(
        collections
            .share_with_user(
                setup.alice,
                Kind::Calendar,
                "personal",
                setup.alice,
                Role::View
            )
            .await
            .is_err(),
        "not with the owner"
    );
    collections
        .leave(mallory, Kind::Calendar, &for_carol)
        .await
        .unwrap();
    assert!(
        collections
            .access(mallory, Kind::Calendar, &for_carol)
            .await
            .is_err()
    );
    setup.world.cloud.groups.delete(group.id).await.unwrap();
    assert_eq!(
        collections
            .access(setup.bob, Kind::Calendar, &setup.shared)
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
    assert!(collections.shares_of(setup.alice, Kind::Calendar, "personal").await.unwrap().iter().all(|entry| !matches!(entry.grantee, acloud_core::collections::Grantee::User { id, .. } if id == setup.bob)));
}

#[sqlx::test]
async fn address_books_share_without_a_busy_role(db: PgPool) {
    let setup = setup(db, Role::View).await;
    let collections = &setup.world.cloud.collections;
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c1\r\nFN:Eva Berg\r\nEND:VCARD\r\n";
    collections
        .put(
            setup.alice,
            Kind::AddressBook,
            "contacts",
            "c1.vcf",
            card,
            Condition::None,
        )
        .await
        .unwrap();
    assert!(
        collections
            .share_with_user(
                setup.alice,
                Kind::AddressBook,
                "contacts",
                setup.bob,
                Role::Busy
            )
            .await
            .is_err()
    );
    collections
        .share_with_user(
            setup.alice,
            Kind::AddressBook,
            "contacts",
            setup.bob,
            Role::View,
        )
        .await
        .unwrap();
    let book = home_uri("contacts", "alice");
    let viewer = collections
        .access(setup.bob, Kind::AddressBook, &book)
        .await
        .unwrap();
    assert_eq!(
        (viewer.owner_id, viewer.role, viewer.grants.write),
        (setup.alice, Role::View, false)
    );
    let seen = collections
        .object(viewer.owner_id, Kind::AddressBook, "contacts", "c1.vcf")
        .await
        .unwrap();
    assert!(seen.data.contains("Eva Berg"));
    collections
        .share_with_user(
            setup.alice,
            Kind::AddressBook,
            "contacts",
            setup.bob,
            Role::Edit,
        )
        .await
        .unwrap();
    let editor = collections
        .access(setup.bob, Kind::AddressBook, &book)
        .await
        .unwrap();
    assert!(editor.grants.write && !editor.grants.manage);
}

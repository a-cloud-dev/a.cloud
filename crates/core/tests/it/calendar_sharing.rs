use acloud_core::Error;
use acloud_core::calendar::{Visibility, mask_text, visibility};
use acloud_core::collections::{Access, Kind, Role, home_uri};
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::common::{World, user, world};

pub(crate) fn plain(uid: &str, summary: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nSUMMARY:{summary}\r\nLOCATION:Raum 5\r\nDESCRIPTION:vertraulich\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

pub(crate) struct Setup {
    pub(crate) world: World,
    pub(crate) alice: i64,
    pub(crate) bob: i64,
    pub(crate) shared: String,
}

pub(crate) async fn setup(db: PgPool, role: Role) -> Setup {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let bob = user(&world, "bob").await;
    let collections = &world.cloud.collections;
    for (uid, summary, extra) in [
        ("open", "Teamsitzung", ""),
        ("secret", "Arzttermin", "CLASS:CONFIDENTIAL\r\n"),
        ("hidden", "Geheim", "CLASS:PRIVATE\r\n"),
    ] {
        collections
            .put(
                alice,
                Kind::Calendar,
                "personal",
                &format!("{uid}.ics"),
                &plain(uid, summary, extra),
                Condition::None,
            )
            .await
            .unwrap();
    }
    collections
        .share_with_user(alice, Kind::Calendar, "personal", bob, role)
        .await
        .unwrap();
    Setup {
        world,
        alice,
        bob,
        shared: home_uri("personal", "alice"),
    }
}

async fn access(setup: &Setup, user: i64) -> Access {
    let collections = &setup.world.cloud.collections;
    let found = collections.access(user, Kind::Calendar, &setup.shared);
    found.await.unwrap()
}

fn seen(role: Role) -> [Visibility; 3] {
    ["PUBLIC", "CONFIDENTIAL", "PRIVATE"].map(|class| visibility(role, class))
}

#[sqlx::test]
async fn a_viewer_sees_open_events_a_block_for_confidential_ones_and_no_private_ones(db: PgPool) {
    let setup = setup(db, Role::View).await;

    let granted = access(&setup, setup.bob).await;

    assert_eq!((granted.owner_id, granted.role), (setup.alice, Role::View));
    assert_eq!(
        seen(granted.role),
        [Visibility::Full, Visibility::Masked, Visibility::Hidden]
    );
    let grants = granted.grants;
    assert_eq!(
        (grants.details, grants.write, grants.manage),
        (true, false, false)
    );
    assert_eq!(seen(Role::Owner), [Visibility::Full; 3]);
}

#[sqlx::test]
async fn a_masked_event_keeps_its_time_and_nothing_else(db: PgPool) {
    let setup = setup(db, Role::Busy).await;
    let collections = &setup.world.cloud.collections;
    let object = collections
        .object(setup.alice, Kind::Calendar, "personal", "secret.ics")
        .await
        .unwrap();

    let masked = mask_text(&object.data).unwrap();

    assert!(masked.contains("SUMMARY:Busy"), "{masked}");
    assert!(masked.contains("DTSTART:20260310T090000Z"), "{masked}");
    for secret in ["Arzttermin", "Raum 5", "vertraulich", "LOCATION"] {
        assert!(!masked.contains(secret), "{masked}");
    }
}

#[sqlx::test]
async fn busy_only_shows_nothing_but_busy_blocks(db: PgPool) {
    let setup = setup(db, Role::Busy).await;

    let granted = access(&setup, setup.bob).await;

    assert_eq!(seen(granted.role), [Visibility::Masked; 3]);
    assert!(!granted.grants.details && !granted.grants.write);
    let calendars = &setup.world.cloud.calendars;
    let busy = calendars
        .busy(
            setup.bob,
            &[setup.alice],
            1_772_323_200_000,
            1_790_000_000_000,
        )
        .await
        .unwrap();
    assert_eq!(busy[0].intervals.len(), 1);
}

#[sqlx::test]
async fn an_editor_may_write_but_not_manage_and_access_ends_with_the_share(db: PgPool) {
    let setup = setup(db, Role::Edit).await;
    let collections = &setup.world.cloud.collections;
    let granted = access(&setup, setup.bob).await;
    assert!(granted.grants.write && !granted.grants.manage);
    assert_eq!(visibility(granted.role, "CONFIDENTIAL"), Visibility::Masked);
    let mallory = user(&setup.world, "mallory").await;
    assert!(matches!(
        collections
            .access(mallory, Kind::Calendar, &setup.shared)
            .await,
        Err(Error::NotFound)
    ));
    let shares = collections
        .shares_of(setup.alice, Kind::Calendar, "personal")
        .await
        .unwrap();

    collections
        .unshare(setup.alice, shares[0].id)
        .await
        .unwrap();

    assert!(matches!(
        collections
            .access(setup.bob, Kind::Calendar, &setup.shared)
            .await,
        Err(Error::NotFound)
    ));
}

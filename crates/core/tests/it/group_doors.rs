use std::time::Duration;

use acloud_base::audit::{self, Filter};
use acloud_base::{Ask, Ctx, Error};
use acloud_core::iam::{By, Client};
use acloud_core::testing::{groups, invitations};
use acloud_core::users::UserUpdate;
use acloud_core::users::deletion::Fate;
use acloud_people::groups::{GroupChange, delete_groups, save_groups, set_memberships};
use acloud_people::invitations::NewInvitation;
use sqlx::PgPool;

use crate::common::{World, user, world};

const TEST: By<'static> = By::System("test");
const PASSWORD: &str = "a-long-enough-password";

fn person(w: &World, id: i64) -> By<'_> {
    let client = Client {
        address: "10.0.0.1".to_owned(),
        agent: "test".to_owned(),
    };
    By::Person(Ctx::person(id, &w.cloud.iam), client)
}

async fn administrator(w: &World, name: &str) -> i64 {
    let id = user(w, name).await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .expect("admin");
    id
}

fn guest<'a>(email: &'a str, group_ids: &'a [i64]) -> NewInvitation<'a> {
    NewInvitation {
        email,
        display_name: "Guest",
        group_ids,
        quota_bytes: None,
        valid_days: 7,
    }
}

fn account(name: &str, is_admin: bool, is_disabled: bool) -> UserUpdate {
    UserUpdate {
        display_name: name.to_owned(),
        email: None,
        is_admin,
        is_disabled,
        quota_bytes: None,
    }
}

async fn lose(w: &World, maker: i64, how: &str) {
    let users = &w.cloud.users;
    match how {
        "the role taken" => {
            let update = account(how, false, false);
            users.update(&TEST, maker, &update).await.expect(how);
        }
        "disabled" => {
            let update = account(how, true, true);
            users.update(&TEST, maker, &update).await.expect(how);
        }
        "deleted" => {
            users.remove(&TEST, maker, Fate::Keep, 30).await.expect(how);
        }
        "erased" => acloud_core::testing::leaving::remove_and_erase(users, maker)
            .await
            .expect(how),
        _ => {}
    }
}

#[sqlx::test]
async fn an_invitation_counts_only_while_its_maker_is_an_enabled_administrator(db: PgPool) {
    let w = world(db);
    administrator(&w, "root").await;
    let cases = [
        ("the role taken", false),
        ("disabled", false),
        ("deleted", false),
        ("erased", false),
        ("still administrator", true),
    ];
    for (number, (how, stands)) in cases.into_iter().enumerate() {
        let maker = administrator(&w, &format!("maker{number}")).await;
        let email = format!("guest{number}@example.org");
        let made = invitations::invite(&w.cloud, maker, guest(&email, &[])).await;
        let (invitation, token) = made.expect(how);

        lose(&w, maker, how).await;

        let listed = invitations::pending(&w.cloud).await.expect(how);
        let is_listed = listed.iter().any(|found| found.id == invitation.id);
        assert_eq!(is_listed, stands, "listed, {how}");
        let opened = invitations::open(&w.cloud, &token).await;
        assert_eq!(opened.is_ok(), stands, "opened, {how}: {opened:?}");
        let name = format!("guest{number}");
        let accepted = invitations::accept(&w.cloud, &token, &name, PASSWORD).await;
        match accepted {
            Ok(_) => assert!(stands, "accepted, {how}"),
            Err(error) => assert!(
                !stands && matches!(error, Error::NotFound),
                "{how}: {error:?}"
            ),
        }
    }
}

#[sqlx::test]
async fn an_invitation_is_always_made_by_a_person(db: PgPool) {
    let w = world(db);
    let mut tx = w.cloud.base.begin();

    let made =
        acloud_people::invitations::invite(&mut tx, &TEST, guest("a@example.org", &[])).await;

    assert!(matches!(made, Err(Error::Forbidden)), "{made:?}");
}

async fn two_are_waiting(db: &PgPool) {
    let waiting = "SELECT count(*) FROM pg_stat_activity
                   WHERE datname = current_database() AND wait_event_type = 'Lock'";
    while sqlx::query_scalar::<_, i64>(waiting)
        .fetch_one(db)
        .await
        .expect("waiting")
        < 2
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn put_into(w: &World, by: i64, person_id: i64, group: i64) -> acloud_base::Result<()> {
    let mut tx = w.cloud.base.begin();
    set_memberships(&mut tx, &person(w, by), person_id, &[group]).await?;
    tx.commit().await
}

#[sqlx::test]
async fn two_administrators_placing_each_other_at_once_both_succeed(db: PgPool) {
    let w = world(db);
    let ada = administrator(&w, "ada").await;
    let ben = administrator(&w, "ben").await;
    let staff = groups::create(&w.cloud, "staff").await.expect("group");
    let mut held = w.db.begin().await.expect("tx");
    sqlx::query("SELECT id FROM users WHERE id = ANY($1) FOR SHARE")
        .bind(vec![ada, ben])
        .execute(&mut *held)
        .await
        .expect("held");

    let (first, second, ()) = tokio::join!(
        put_into(&w, ada, ben, staff.id),
        put_into(&w, ben, ada, staff.id),
        async {
            two_are_waiting(&w.db).await;
            held.commit().await.expect("release");
        },
    );

    first.expect("ada");
    second.expect("ben");
}

async fn labels(w: &World, action: &str) -> Vec<String> {
    let filter = Filter {
        action: Some(action.to_owned()),
        ..Filter::default()
    };
    let mut connection = w.cloud.base.connection().await.expect("connection");
    let found = audit::search(&mut connection, &filter, &Ask::first(10)).await;
    let found = found.expect("trail").items;
    found.into_iter().map(|event| event.object_label).collect()
}

#[sqlx::test]
async fn the_trail_names_what_was_changed_as_it_was_before(db: PgPool) {
    let w = world(db);
    let root = administrator(&w, "root").await;
    let eve = user(&w, "eve").await;
    let by = person(&w, root);
    let staff = groups::create(&w.cloud, "staff").await.expect("group");
    let made = invitations::invite(&w.cloud, root, guest("gus@example.org", &[])).await;
    let (invitation, _) = made.expect("invitation");
    let change = GroupChange {
        id: Some(staff.id),
        name: Some("crew"),
        members: Some(&[eve]),
    };

    let mut tx = w.cloud.base.begin();
    save_groups(&mut tx, &by, &[change]).await.expect("save");
    set_memberships(&mut tx, &by, eve, &[staff.id])
        .await
        .expect("memberships");
    delete_groups(&mut tx, &by, &[staff.id])
        .await
        .expect("delete");
    acloud_people::invitations::revoke(&mut tx, &by, &[invitation.id])
        .await
        .expect("revoke");
    tx.commit().await.expect("commit");

    assert_eq!(labels(&w, "admin.group.members").await, ["staff"]);
    assert_eq!(labels(&w, "admin.user.groups").await, ["eve"]);
    assert_eq!(labels(&w, "admin.group.delete").await, ["crew"]);
    assert_eq!(
        labels(&w, "admin.invitation.revoke").await,
        ["gus@example.org"]
    );
}

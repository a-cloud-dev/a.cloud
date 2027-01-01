use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::identity::Resolution;
use acloud_core::testing::filing::{Condition, Put};
use acloud_core::users::deletion::Fate;
use acloud_core::users::{NewUser, User, UserUpdate, import};
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, SharedWith};
use acloud_files::uploads::{Space, Upload};
use acloud_people::leaving::Step;
use sqlx::PgPool;

use crate::backup::{KEY, empty_instance};
use crate::common::*;
use crate::leaving::{FILES, GONE, OWNED, administrator, closed, count, small_steps, tree_of};
use crate::sso::{claims, provider, resolve};

const TEST: By<'static> = By::System("test");

fn enabled(user: &User) -> UserUpdate {
    UserUpdate {
        display_name: user.display_name.clone(),
        email: None,
        is_admin: false,
        is_disabled: false,
        quota_bytes: None,
    }
}

fn is_refused<T>(tried: &Result<T, Error>) -> bool {
    matches!(tried, Err(Error::Invalid { field: "user", reason }) if reason == acloud_base::BEING_DELETED)
}

#[sqlx::test]
async fn nothing_brings_an_account_back_once_it_is_leaving(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let leaver = tree_of(&w, "leaver").await.person;
    closed(&w, leaver).await;
    let users = &w.cloud.users;
    let found = users.find(leaver).await.unwrap();

    assert!(is_refused(&users.restore(&TEST, leaver).await));
    assert!(is_refused(&users.set_disabled(&TEST, leaver, false).await));
    let enabled = enabled(&found);
    assert!(matches!(
        users.update(&TEST, leaver, &enabled).await,
        Err(Error::NotFound)
    ));

    let same_name = NewUser {
        username: "leaver".to_owned(),
        display_name: "Again".to_owned(),
        email: None,
        password: "another long password".to_owned(),
        is_admin: false,
        quota_bytes: None,
    };
    assert!(matches!(
        users.create(&TEST, same_name).await,
        Err(Error::AlreadyExists(_))
    ));
    let rows = import::parse("username\nleaver\n").unwrap();
    users.import(&TEST, rows, false, false).await.unwrap();
    assert!(users.find(leaver).await.unwrap().is_disabled);
    assert!(users.credentials(leaver).await.is_err());

    small_steps(&w).finish(leaver).await.unwrap();
    assert!(users.find(leaver).await.is_err());
}

#[sqlx::test]
async fn single_sign_on_opens_no_leaving_account_and_makes_no_second_one(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let provider = provider(&w, |form| form.auto_create = true).await;
    let known = claims("leaver", Some("leaver@example.test"), true);
    let Resolution::SignedIn { user, .. } = resolve(&w, &provider, &known, None).await else {
        panic!("the first sign-in makes the account");
    };
    closed(&w, user.id).await;

    let again = resolve(&w, &provider, &known, None).await;

    assert!(matches!(again, Resolution::Denied(_)), "{again:?}");
    assert!(w.cloud.users.find(user.id).await.unwrap().is_disabled);
    small_steps(&w).finish(user.id).await.unwrap();
    assert!(w.cloud.users.find(user.id).await.is_err());
}

#[sqlx::test]
async fn beginning_twice_is_one_beginning_in_the_trail(db: PgPool) {
    let w = world(db);
    let root = administrator(&w).await;
    let leaver = tree_of(&w, "leaver").await.person;
    let users = &w.cloud.users;
    users.remove(&TEST, leaver, Fate::Keep, 30).await.unwrap();

    users
        .begin_purge(&w.cloud.by(root), leaver, None)
        .await
        .unwrap();
    users.begin_purge(&TEST, leaver, None).await.unwrap();
    small_steps(&w).finish(leaver).await.unwrap();

    let trail: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT action, actor_name, object_label FROM audit_events
         WHERE action IN ('admin.user.purge', 'admin.user.erased') ORDER BY id",
    )
    .fetch_all(&w.db)
    .await
    .unwrap();
    let row = |action: &str| (action.to_owned(), "root".to_owned(), "leaver".to_owned());
    assert_eq!(trail, [row("admin.user.purge"), row("admin.user.erased")]);
}

#[sqlx::test]
async fn a_team_folder_leaves_in_steps_and_cannot_be_restored(db: PgPool) {
    let w = world(db);
    let ann = administrator(&w).await;
    let team = w.cloud.teams.create("Old", None).await.unwrap();
    for number in 0..FILES {
        let name = format!("{number}.txt");
        file(&w, team.account_id, team.node_id, &name, "team").await;
    }
    w.cloud.teams.delete(team.id).await.unwrap();
    let by = w.cloud.by(ann);

    w.cloud.teams.begin_purge(&by, team.id).await.unwrap();
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);

    assert!(is_refused(&w.cloud.teams.restore(team.id).await));
    let folders = w.cloud.teams.list().await.unwrap();
    let shown = w.cloud.teams.leaving(&folders).await.unwrap()[&team.account_id].clone();
    assert!(0 < shown.done && shown.done < shown.all);
    small_steps(&w).finish(team.account_id).await.unwrap();
    assert!(w.cloud.teams.find(team.id).await.is_err());
    let ends: (String, String, String) = sqlx::query_as(
        "SELECT object_id, object_label, actor_name FROM audit_events
         WHERE action = 'admin.team_folder.erased'",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    let expected = (team.id.to_string(), "Old".to_owned(), "root".to_owned());
    assert_eq!(ends, expected);
    assert_eq!(count(&w.db, GONE, team.account_id).await, 0);
}

#[sqlx::test]
async fn shares_and_links_are_dead_before_the_first_step(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let mate = user(&w, "mate").await;
    let tree = tree_of(&w, "leaver").await;
    share_with(&w, tree.person, tree.docs, mate, Permissions::EDITOR).await;
    let link = w
        .cloud
        .shares()
        .create(
            tree.person,
            tree.docs,
            Grantee::Link,
            terms(Permissions::READ),
        )
        .await
        .unwrap();
    let SharedWith::Link { token, .. } = &link.with else {
        panic!("a link");
    };
    let uploads = &w.cloud.uploads;
    let parts = Upload {
        person: mate,
        name: "begun-before",
    };
    uploads.begin(parts).await.unwrap();
    let part = futures_util::stream::iter([Ok::<_, std::io::Error>("late".into())]);
    uploads
        .put_chunk(parts, "1", part, Space::default())
        .await
        .unwrap();

    closed(&w, tree.person).await;

    assert!(w.cloud.shares().open_link(token).await.is_err());
    assert!(w.cloud.files().find(mate, tree.note).await.is_err());
    let late = uploads.assemble(parts, None, None).await.unwrap();
    let put = Put {
        parent_id: tree.docs,
        name: "late.txt".to_owned(),
        blob: late,
        mtime: None,
        condition: Condition::None,
        checksum: None,
    };
    assert!(w.cloud.files().put(mate, put).await.is_err());
    assert!(
        try_file(&w, mate, tree.docs, "new.txt", "new")
            .await
            .is_err()
    );
    small_steps(&w).finish(tree.person).await.unwrap();
    assert_eq!(count(&w.db, OWNED, tree.person).await, 0);
}

#[sqlx::test]
async fn a_backup_from_the_middle_goes_on_after_it_is_restored(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let tree = tree_of(&w, "leaver").await;
    closed(&w, tree.person).await;
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);
    let left = count(&w.db, OWNED, tree.person).await;
    let dir = tempfile::tempdir().unwrap();

    w.cloud.backups.create(dir.path(), KEY).await.unwrap();

    let (other, _data) = empty_instance().await;
    other.backups.restore(dir.path(), KEY).await.unwrap();

    assert_eq!(count(&other.db, OWNED, tree.person).await, left);
    assert!(is_refused(&other.users.restore(&TEST, tree.person).await));
    other.users.steps().finish(tree.person).await.unwrap();
    assert!(other.users.find(tree.person).await.is_err());
    assert_eq!(count(&other.db, GONE, tree.person).await, 1);
}

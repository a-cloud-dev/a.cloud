#![expect(clippy::expect_used)]

use crate::support;
use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_core::confirmations::Unconfirmed;
use acloud_core::installations::{State, Wanted};
use acloud_core::testing::aging;
use acloud_core::testing::settings::store;
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_files::locks::NewLock;
use acloud_files::shares::{Grantee, Terms};
use app::support::retention::DELETED_ACCOUNTS_KEY;
use laravel::testing::prelude::*;

const DAY: i64 = 86_400;

async fn sweep(app: &Application) {
    app.tick("sweep-storage").await.expect("the sweep succeeds");
}

async fn erase_the_expired(app: &Application) {
    sweep(app).await;
    app.tick("leaving").await.expect("steps");
}

fn terms(permissions: Permissions) -> Terms<'static> {
    Terms {
        permissions,
        expires_at: Some(unix_now() + DAY),
        password: None,
    }
}

async fn share(cloud: &Cloud, from: i64, node: i64, to: i64, permissions: Permissions) -> i64 {
    cloud
        .shares()
        .create(from, node, Grantee::Person(to), terms(permissions))
        .await
        .expect("share")
        .id
}

async fn member(app: &Application, name: &str) -> i64 {
    support::member(app, name, false).await.user.id
}

async fn expire(cloud: &Cloud, share_id: i64) {
    aging::expire_share(&cloud.db, share_id)
        .await
        .expect("expire");
}

async fn exists(cloud: &Cloud, user_id: i64) -> bool {
    cloud.users.find(user_id).await.is_ok()
}

async fn deleted_for(cloud: &Cloud, id: i64, age: i64) {
    cloud
        .users
        .remove(&acloud_core::iam::By::System("test"), id, Fate::Keep, 30)
        .await
        .expect("delete");
    aging::set_deleted_at(&cloud.db, id, unix_now() - age)
        .await
        .expect("age");
}

async fn folder(cloud: &Cloud, owner: i64, name: &str) -> i64 {
    let root = cloud.files().root(owner).await.expect("root").node.id;
    cloud
        .files()
        .create_dir(owner, root, name)
        .await
        .expect("folder")
        .node
        .id
}

#[laravel::test(app = support::app)]
async fn the_hourly_storage_sweep_runs_to_completion(app: Application) {
    sweep(&app).await;
}

async fn one_expired_and_reshared_share_and_one_running(cloud: &Cloud, users: [i64; 3]) -> i64 {
    let [ann, ben, cat] = users;
    let ended = folder(cloud, ann, "ended").await;
    let running = folder(cloud, ann, "running").await;
    let expired = share(cloud, ann, ended, ben, Permissions::ALL).await;
    share(cloud, ben, ended, cat, Permissions::READ).await;
    expire(cloud, expired).await;
    share(cloud, ann, running, ben, Permissions::READ).await
}

async fn given_by(cloud: &Cloud, user_id: i64) -> Vec<i64> {
    let shares = cloud.shares().given_by(user_id).await.expect("shares");
    shares.iter().map(|share| share.id).collect()
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_removes_expired_shares_and_what_was_reshared_from_them(
    app: Application,
) {
    let users = [
        member(&app, "ann").await,
        member(&app, "ben").await,
        member(&app, "cat").await,
    ];
    let cloud = app.resolve::<Cloud>().await;
    let fresh = one_expired_and_reshared_share_and_one_running(&cloud, users).await;

    sweep(&app).await;

    assert_eq!(given_by(&cloud, users[0]).await, [fresh]);
    assert!(given_by(&cloud, users[1]).await.is_empty());
    assert_eq!(aging::leftovers(&cloud.db).await.expect("count")[0], 1);
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_removes_stale_extracts(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    for (blob, at) in [("a", 1), ("b", unix_now())] {
        aging::cache_extract(&cloud.db, &blob.repeat(64), at)
            .await
            .expect("cache");
    }

    sweep(&app).await;

    let [_, extracts] = aging::leftovers(&cloud.db).await.expect("count");
    assert_eq!(extracts, 1);
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_forgets_what_the_assistant_asked_and_nobody_answered(app: Application) {
    let ann = member(&app, "ann").await;
    let cloud = app.resolve::<Cloud>().await;
    let asked = Unconfirmed {
        tool: "move".to_owned(),
        app: "files".to_owned(),
        arguments: serde_json::json!({"to": "a private folder"}),
    };
    let kept = cloud.confirmations.keep(ann, &asked).await;
    kept.expect("asked");

    sweep(&app).await;
    let fresh = aging::kept_confirmations(&cloud.db).await;
    assert_eq!(fresh.expect("count"), 1);
    aging::age_confirmations(&cloud.db, 601).await.expect("age");
    sweep(&app).await;

    let left = aging::kept_confirmations(&cloud.db).await;
    assert_eq!(left.expect("count"), 0);
}

const fn notes(app: &str, actor: i64) -> Wanted<'_> {
    Wanted {
        app,
        name: "Notes",
        actor,
        request: "first",
    }
}

async fn states(cloud: &Cloud) -> [Option<State>; 2] {
    let of = async |app| cloud.installations.state(app).await.expect("state");
    [of("finished").await, of("running").await]
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_forgets_a_finished_installation_after_a_day(app: Application) {
    let ann = member(&app, "ann").await;
    let cloud = app.resolve::<Cloud>().await;
    let (all, done) = (&cloud.installations, serde_json::json!("installed"));
    for one in [notes("finished", ann), notes("running", ann)] {
        all.begin(one, "worker").await.expect("begun");
    }
    let ended = all.end(notes("finished", ann), "worker", &done).await;
    ended.expect("ended");

    let nearly = aging::age_installations(&cloud.db, DAY - 60).await;
    nearly.expect("age");
    sweep(&app).await;
    let stopped = Some(State::Stopped);
    assert_eq!(
        states(&cloud).await,
        [Some(State::Over(done)), stopped.clone()]
    );
    aging::age_installations(&cloud.db, 61).await.expect("age");
    sweep(&app).await;

    assert_eq!(states(&cloud).await, [None, stopped]);
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_erases_deleted_accounts_when_the_shown_period_ended(app: Application) {
    let admin = support::member(&app, "admin", true).await.user.id;
    let gone = member(&app, "gone").await;
    let kept = member(&app, "kept").await;
    let cloud = app.resolve::<Cloud>().await;
    deleted_for(&cloud, gone, 31 * DAY).await;
    deleted_for(&cloud, kept, 29 * DAY).await;

    erase_the_expired(&app).await;

    let waiting = cloud.users.deleted().await.expect("deleted accounts");
    assert_eq!(
        waiting.iter().map(|a| a.user.id).collect::<Vec<_>>(),
        [kept]
    );
    assert!(!exists(&cloud, gone).await);
    assert!(exists(&cloud, admin).await);
}

#[laravel::test(app = support::app)]
async fn no_retention_setting_makes_the_sweep_erase_an_account_early(app: Application) {
    support::member(&app, "admin", true).await;
    let gone = support::member(&app, "gone", false).await.user.id;
    let cloud = app.resolve::<Cloud>().await;
    deleted_for(&cloud, gone, 2 * DAY).await;

    for value in [
        "0",
        "-1",
        "",
        "soon",
        "1.5",
        "9223372036854775807",
        "99999999999999999999",
    ] {
        store(&cloud.base, DELETED_ACCOUNTS_KEY, value)
            .await
            .expect("setting");
        erase_the_expired(&app).await;
        assert!(cloud.users.find(gone).await.is_ok(), "{value:?}");
    }

    store(&cloud.base, DELETED_ACCOUNTS_KEY, "1")
        .await
        .expect("setting");
    erase_the_expired(&app).await;
    assert!(cloud.users.find(gone).await.is_err());
}

async fn locked_folder_with_an_expired_share(cloud: &Cloud, owner: i64, other: i64) -> i64 {
    let shared = folder(cloud, owner, "shared").await;
    let expired = share(cloud, owner, shared, other, Permissions::READ).await;
    expire(cloud, expired).await;
    let lock = NewLock {
        node_id: shared,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "",
        timeout: 60,
    };
    acloud_core::testing::locks::lock(cloud, owner, &lock)
        .await
        .expect("lock");
    acloud_core::testing::expire_all_locks(&cloud.db)
        .await
        .expect("expire locks");
    expired
}

async fn refuse(cloud: &Cloud, table: &str, id: i64) {
    aging::refuse_deleting(&cloud.owner, table, id)
        .await
        .expect("refuse deleting");
}

async fn failing_sweep(app: &Application) -> String {
    app.tick("sweep-storage")
        .await
        .expect_err("the sweep reports the failure")
        .to_string()
}

async fn assert_the_rest_was_done(cloud: &Cloud, stuck: i64, gone: i64) {
    assert!(exists(cloud, stuck).await);
    assert!(!exists(cloud, gone).await);
    assert_eq!(aging::lock_count(&cloud.db).await.expect("locks"), 0);
}

#[laravel::test(app = support::app)]
async fn one_failing_cleanup_does_not_stop_the_others_and_is_reported(app: Application) {
    let ann = support::member(&app, "ann", true).await.user.id;
    let ben = member(&app, "ben").await;
    let stuck = member(&app, "stuck").await;
    let gone = member(&app, "gone").await;
    let cloud = app.resolve::<Cloud>().await;
    let expired = locked_folder_with_an_expired_share(&cloud, ann, ben).await;
    deleted_for(&cloud, stuck, 32 * DAY).await;
    deleted_for(&cloud, gone, 31 * DAY).await;
    refuse(&cloud, "users", stuck).await;
    refuse(&cloud, "shares", expired).await;

    let message = failing_sweep(&app).await;

    app.tick("leaving").await.expect("steps");
    assert!(message.contains("expired shares"), "{message}");
    assert_the_rest_was_done(&cloud, stuck, gone).await;
}

#[laravel::test(app = support::app)]
async fn versions_that_cannot_be_removed_do_not_stop_the_storage_sweep(app: Application) {
    let ann = member(&app, "ann").await;
    let ben = member(&app, "ben").await;
    let cloud = app.resolve::<Cloud>().await;
    locked_folder_with_an_expired_share(&cloud, ann, ben).await;
    aging::lose_versions(&cloud.owner).await.expect("lose");

    let message = failing_sweep(&app).await;

    assert!(message.contains("old versions of apps"), "{message}");
    assert_eq!(aging::lock_count(&cloud.db).await.expect("locks"), 0);
    assert!(given_by(&cloud, ann).await.is_empty());
}

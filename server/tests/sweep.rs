#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::Cloud;
use acloud_core::files::Permissions;
use acloud_core::locks::NewLock;
use acloud_core::mail::NewQueued;
use acloud_core::secret::unix_now;
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::aging;
use acloud_core::users::deletion::Fate;
use app::support::retention::DELETED_ACCOUNTS_KEY;
use bytes::Bytes;
use laravel::testing::prelude::*;

const DAY: i64 = 86_400;
const MESSAGE: &[u8] =
    b"From: a@example.test\r\nTo: b@example.test\r\nSubject: kept\r\n\r\ntext\r\n";

async fn sweep(app: &Application) {
    app.tick("sweep-storage").await.expect("the sweep succeeds");
}

fn terms(permissions: Permissions) -> ShareTerms {
    ShareTerms {
        permissions,
        expires_at: Some(unix_now() + DAY),
        password: PasswordChange::Keep,
    }
}

async fn share(cloud: &Cloud, from: i64, node: i64, to: i64, permissions: Permissions) -> i64 {
    cloud
        .shares
        .create(from, node, NewGrantee::User(to), terms(permissions))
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
        .remove(id, Fate::Keep, 30)
        .await
        .expect("delete");
    aging::set_deleted_at(&cloud.db, id, unix_now() - age)
        .await
        .expect("age");
}

async fn folder(cloud: &Cloud, owner: i64, name: &str) -> i64 {
    let root = cloud.files.root(owner).await.expect("root").node.id;
    cloud
        .files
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
    share(cloud, ben, ended, cat, Permissions::VIEWER).await;
    expire(cloud, expired).await;
    share(cloud, ann, running, ben, Permissions::VIEWER).await
}

async fn given_by(cloud: &Cloud, user_id: i64) -> Vec<i64> {
    let shares = cloud.shares.given_by(user_id).await.expect("shares");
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
async fn the_storage_sweep_removes_old_queue_entries_and_keeps_recent_ones(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let mut queued = Vec::new();
    for _ in 0..2 {
        let id = cloud
            .mail
            .enqueue(NewQueued {
                user_id: None,
                envelope_from: "a@example.test".to_owned(),
                recipients: vec!["b@far.example".to_owned()],
                raw: Bytes::from_static(MESSAGE),
                dsn_needed: false,
            })
            .await
            .expect("enqueue");
        queued.push(id);
    }
    for (id, age) in [(queued[0], 8 * DAY), (queued[1], DAY)] {
        aging::set_mail_finished_at(&cloud.db, id, unix_now() - age)
            .await
            .expect("finish");
    }

    sweep(&app).await;

    assert!(cloud.mail.queue_item(queued[0]).await.is_err());
    assert!(cloud.mail.queue_item(queued[1]).await.is_ok());
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_removes_orphaned_mail_stale_extracts_and_folded_edits(app: Application) {
    let ann = support::member(&app, "ann", false).await.user.id;
    let ben = support::member(&app, "ben", false).await.user.id;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .mail
        .deliver(&[ann, ben], Bytes::from_static(MESSAGE))
        .await
        .expect("deliver");
    aging::unlink_mail(&cloud.db, ann).await.expect("orphan");
    for (blob, at) in [("a", 1), ("b", unix_now())] {
        aging::cache_extract(&cloud.db, &blob.repeat(64), at)
            .await
            .expect("cache");
    }
    for (name, at) in [("old", 1), ("new", unix_now())] {
        let file = folder(&cloud, ann, name).await;
        aging::folded_edit(&cloud.db, file, at).await.expect("edit");
    }

    sweep(&app).await;

    let [_, _, messages, threads, extracts, edits] =
        aging::leftovers(&cloud.db).await.expect("count");
    assert_eq!([messages, threads, extracts, edits], [1, 1, 1, 1]);
}

#[laravel::test(app = support::app)]
async fn the_storage_sweep_erases_deleted_accounts_when_the_shown_period_ended(app: Application) {
    let admin = support::member(&app, "admin", true).await.user.id;
    let gone = member(&app, "gone").await;
    let kept = member(&app, "kept").await;
    let cloud = app.resolve::<Cloud>().await;
    deleted_for(&cloud, gone, 31 * DAY).await;
    deleted_for(&cloud, kept, 29 * DAY).await;

    sweep(&app).await;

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
        cloud
            .settings
            .set(DELETED_ACCOUNTS_KEY, value)
            .await
            .expect("setting");
        sweep(&app).await;
        assert!(cloud.users.find(gone).await.is_ok(), "{value:?}");
    }

    cloud
        .settings
        .set(DELETED_ACCOUNTS_KEY, "1")
        .await
        .expect("setting");
    sweep(&app).await;
    assert!(cloud.users.find(gone).await.is_err());
}

async fn locked_folder_with_an_expired_share(cloud: &Cloud, owner: i64, other: i64) -> i64 {
    let shared = folder(cloud, owner, "shared").await;
    let expired = share(cloud, owner, shared, other, Permissions::VIEWER).await;
    expire(cloud, expired).await;
    let lock = NewLock {
        node_id: shared,
        is_exclusive: true,
        is_infinite: false,
        owner_info: String::new(),
        timeout: 60,
    };
    cloud.locks.acquire(owner, lock).await.expect("lock");
    acloud_core::testing::expire_all_locks(&cloud.db)
        .await
        .expect("expire locks");
    expired
}

async fn refuse(cloud: &Cloud, table: &str, id: i64) {
    aging::refuse_deleting(&cloud.db, table, id)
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

    assert!(
        message.contains("expired shares, deleted accounts"),
        "{message}"
    );
    assert_the_rest_was_done(&cloud, stuck, gone).await;
}

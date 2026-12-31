use std::sync::Arc;
use std::time::{Duration, Instant};

use acloud_core::testing::rewrites;
use acloud_platform::testing::outside::without_painter;
use acloud_platform::{CallBlobs, Host, Keep, PluginEntry};
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

use crate::drive::{MAIN, by, give, own_file};
use crate::drive_ends::Opened;
use crate::harness::Env;
use crate::lists::acting;
use crate::vault::TestVault;

const HOUR: i64 = 3600;
const LONG_BEFORE_A_WAIT_ENDS: Duration = Duration::from_secs(5);
const GIB: i64 = 1 << 30;
const BUSY: &str = "another large file of yours is being saved, try again in a moment";

fn server(env: &Env) -> Host {
    Host::new(&env.cloud, without_painter(Arc::new(TestVault)))
}

async fn save(
    (server, env): (&Host, &Env),
    (person, node, version): (i64, i64, &str),
    text: &str,
) -> CapabilityResult<PluginEntry> {
    let acting = acting(env, person, MAIN);
    let mut call = CallBlobs::default();
    let mut upload = server.blobs.start("end", "text/plain")?;
    upload.write(text.as_bytes()).await?;
    let end = server.blobs.finish(&acting, upload, &mut call).await?.id;
    let (id, terms) = (node.to_string(), (version, Keep::Running));
    let drive = &server.drive;
    drive
        .replace_end(&acting, &id, (7, &end), terms, &call)
        .await
}

async fn version_of(env: &Env, node: i64) -> String {
    env.cloud
        .files()
        .find(env.ada, node)
        .await
        .unwrap()
        .node
        .etag
}

fn refusal(outcome: CapabilityResult<PluginEntry>) -> String {
    match outcome {
        Err(CapabilityError::Limit(reason)) => reason,
        other => panic!("not refused for a limit: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ten_gigabytes_an_hour_are_counted_for_a_person_over_all_servers() {
    let file = Opened::new().await;
    let env = &file.env;
    let (one, two) = (server(env), server(env));
    let (ada, db) = (env.ada, &env.cloud.db);
    let first = file.version().await;
    save((&one, env), (ada, file.node, &first), "!")
        .await
        .unwrap();
    assert_eq!(rewrites::counted(db, ada).await.unwrap(), [8]);
    let left = 10 * GIB - 8 - 9;
    rewrites::finished(db, ada, left, HOUR - 600).await.unwrap();

    let second = file.version().await;
    let within = save((&two, env), (ada, file.node, &second), "!!").await;
    let third = within.unwrap().version;
    let over = refusal(save((&one, env), (ada, file.node, &third), "!").await);

    assert_eq!(
        over,
        "10 GiB of large files an hour at most, it goes on in 10 minutes"
    );
    assert_eq!(file.text().await, "content!!");
    let other = own_file(env, env.bob, "b.pdf").await;
    give(env, env.bob, other, true).await.unwrap();
    let found = env.cloud.files().find(env.bob, other).await.unwrap();
    let theirs = save((&one, env), (env.bob, other, &found.node.etag), "!").await;
    assert!(theirs.is_ok(), "{theirs:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_written_an_hour_ago_counts_no_more() {
    let file = Opened::new().await;
    let env = &file.env;
    let (host, db) = (server(env), &env.cloud.db);
    rewrites::finished(db, env.ada, 10 * GIB, HOUR)
        .await
        .unwrap();

    let version = file.version().await;
    let saved = save((&host, env), (env.ada, file.node, &version), "!").await;
    host.prepare_work("instance", 0).await.unwrap();

    assert!(saved.is_ok(), "{saved:?}");
    assert_eq!(rewrites::counted(db, env.ada).await.unwrap(), [8]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_that_fails_is_not_counted() {
    let file = Opened::new().await;
    let env = &file.env;
    let host = server(env);
    let found = env.cloud.files().find(env.ada, file.node).await.unwrap();
    let content = env.cloud.blobs.local(found.node.content().unwrap()).await;
    let content = content.unwrap();
    std::fs::remove_file(&content).unwrap();

    let etag = &found.node.etag;
    let failed = save((&host, env), (env.ada, file.node, etag), "!").await;

    assert!(failed.is_err());
    let counted = rewrites::counted(&env.cloud.db, env.ada).await.unwrap();
    assert!(counted.is_empty(), "{counted:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_large_file_waits_for_the_first() {
    let file = Opened::new().await;
    let env = &file.env;
    let (one, two) = (server(env), server(env));
    let (ada, db) = (env.ada, &env.cloud.db);
    let other = own_file(env, ada, "b.pdf").await;
    give(env, ada, other, true).await.unwrap();
    let (first, second) = (file.version().await, version_of(env, other).await);

    let (left, right) = tokio::join!(
        save((&one, env), (ada, file.node, &first), "!"),
        save((&two, env), (ada, other, &second), "?"),
    );

    assert!(left.is_ok() && right.is_ok(), "{left:?} {right:?}");
    assert_eq!(rewrites::counted(db, ada).await.unwrap(), [8, 8]);
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_saves_of_the_same_content_the_later_one_is_a_conflict() {
    let file = Opened::new().await;
    let env = &file.env;
    let (one, two) = (server(env), server(env));
    let version = file.version().await;

    let (left, right) = tokio::join!(
        save((&one, env), (env.ada, file.node, &version), "!"),
        save((&two, env), (env.ada, file.node, &version), "?"),
    );

    let (saved, late) = if left.is_ok() {
        (left, right)
    } else {
        (right, left)
    };
    assert!(saved.is_ok(), "{saved:?}");
    assert!(
        matches!(late, Err(CapabilityError::Conflict(_))),
        "{late:?}"
    );
    let counted = rewrites::counted(&env.cloud.db, env.ada).await.unwrap();
    assert_eq!(counted, [8]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_waits_ten_seconds_at_most() {
    let file = Opened::new().await;
    let env = &file.env;
    let host = server(env);
    let version = file.version().await;
    rewrites::running(&env.cloud.db, env.ada, 1).await.unwrap();

    let began = Instant::now();
    let reason = refusal(save((&host, env), (env.ada, file.node, &version), "!").await);

    assert_eq!(reason, BUSY);
    let waited = began.elapsed().as_secs();
    assert!((9..30).contains(&waited), "{waited} s");
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_holds_neither_a_connection_nor_a_lock_and_few_wait_at_once() {
    let file = Opened::new().await;
    let env = &file.env;
    let (host, db) = (server(env), &env.cloud.db);
    let version = file.version().await;
    rewrites::running(db, env.ada, 1).await.unwrap();
    let of_ada = || save((&host, env), (env.ada, file.node, &version), "!");
    let looking = async {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let began = Instant::now();
        let refused = refusal(of_ada().await);
        let took = began.elapsed();
        let mut held = Vec::new();
        for _ in 0..10 {
            held.push(rewrites::held(db).await.unwrap());
            tokio::time::sleep(Duration::from_millis(130)).await;
        }
        rewrites::ended(db, env.ada).await.unwrap();
        (refused, took, held)
    };

    let (left, right, (third, took, held)) = tokio::join!(of_ada(), of_ada(), looking);

    assert_eq!(third, BUSY);
    assert!(took < LONG_BEFORE_A_WAIT_ENDS, "{took:?}");
    let free = held.iter().filter(|held| **held == 0).count();
    assert!(free >= 7, "{held:?}");
    assert_ne!(left.is_ok(), right.is_ok(), "{left:?} {right:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_of_a_server_that_died_holds_nobody_up_for_long() {
    let file = Opened::new().await;
    let env = &file.env;
    let version = file.version().await;
    let db = &env.cloud.db;
    rewrites::running(db, env.ada, 60).await.unwrap();

    let host = server(env);
    let saved = save((&host, env), (env.ada, file.node, &version), "!").await;

    assert!(saved.is_ok(), "{saved:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_that_ends_while_a_save_waits_ends_the_save() {
    let file = Opened::new().await;
    let env = &file.env;
    let (host, db) = (server(env), &env.cloud.db);
    let version = file.version().await;
    rewrites::running(db, env.ada, 1).await.unwrap();
    let withdrawing = async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let gifts = &env.capabilities.gifts;
        gifts.take_back(by(env.ada), file.node).await.unwrap();
        rewrites::ended(db, env.ada).await.unwrap();
    };

    let (saved, ()) = tokio::join!(
        save((&host, env), (env.ada, file.node, &version), "!"),
        withdrawing,
    );

    assert!(matches!(saved, Err(CapabilityError::NotFound)), "{saved:?}");
    assert_eq!(file.text().await, "content");
}

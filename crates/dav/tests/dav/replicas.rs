use acloud_base::Error;
use acloud_core::files::{Permissions, Put};
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::locks::{lock, sweep};
use acloud_files::locks::{self, NewLock};
use axum::http::StatusCode;
use bytes::Bytes;
use futures_util::stream;
use sqlx::PgPool;

use crate::common::{Harness, files};

const EXCLUSIVE: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockinfo>"#;

fn token_of(reply: &crate::common::Reply) -> String {
    reply
        .header("lock-token")
        .trim_matches(['<', '>'])
        .to_owned()
}

async fn blob(harness: &Harness, text: &'static str) -> acloud_files::blobs::StoredBlob {
    let chunks = stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(text.as_bytes()))]);
    harness
        .cloud
        .files
        .blobs()
        .store(chunks, None, ())
        .await
        .unwrap()
        .0
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_lock_taken_on_one_replica_binds_the_other(pool: PgPool) {
    let first = Harness::new(pool).await;
    let second = first.replica();
    first.put("a.txt", "x").await;
    let lock = first.send("LOCK", &files("a.txt"), &[], EXCLUSIVE).await;
    assert_eq!(lock.status, StatusCode::OK);
    let token = token_of(&lock);
    let url = files("a.txt");

    assert_eq!(
        second.put("a.txt", "no token").await.status,
        StatusCode::LOCKED
    );
    let guard = format!("(<{token}>)");
    let held = second
        .send("PUT", &url, &[("if", &guard)], "from the second replica")
        .await;
    assert_eq!(held.status, StatusCode::NO_CONTENT, "{}", held.text());
    assert_eq!(first.get_text(&url).await, "from the second replica");

    let props = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:lockdiscovery/></d:prop></d:propfind>"#;
    assert!(
        second
            .propfind(&url, "0", props)
            .await
            .text()
            .contains(&token)
    );
    let release = second
        .send("UNLOCK", &url, &[("lock-token", &format!("<{token}>"))], "")
        .await;
    assert_eq!(release.status, StatusCode::NO_CONTENT);
    assert_eq!(
        first.put("a.txt", "free").await.status,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_restart_keeps_the_locks(pool: PgPool) {
    let before = Harness::new(pool).await;
    before.put("a.txt", "x").await;
    let lock = before.send("LOCK", &files("a.txt"), &[], EXCLUSIVE).await;
    let token = token_of(&lock);
    let after = before.replica();
    drop(before);
    assert_eq!(after.put("a.txt", "y").await.status, StatusCode::LOCKED);
    let guard = format!("(<{token}>)");
    let held = after
        .send("PUT", &files("a.txt"), &[("if", &guard)], "y")
        .await;
    assert_eq!(held.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn expired_locks_stop_counting_at_once_and_are_swept(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let short = harness.send("LOCK", &files("a.txt"), &[], EXCLUSIVE).await;
    assert_eq!(short.status, StatusCode::OK);
    assert_eq!(harness.put("a.txt", "y").await.status, StatusCode::LOCKED);
    acloud_core::testing::expire_all_locks(&harness.cloud.db)
        .await
        .unwrap();
    assert_eq!(
        harness.put("a.txt", "y").await.status,
        StatusCode::NO_CONTENT
    );
    let again = harness.send("LOCK", &files("a.txt"), &[], EXCLUSIVE).await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(sweep(&harness.cloud).await.unwrap(), 1);
    assert_eq!(sweep(&harness.cloud).await.unwrap(), 0);
    assert_eq!(harness.put("a.txt", "z").await.status, StatusCode::LOCKED);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_web_respects_locks_taken_over_webdav_by_other_people(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, _) = harness.second_user("bob").await;
    harness.send("MKCOL", &files("team"), &[], "").await;
    harness.put("team/doc.txt", "v1").await;
    let team = harness
        .cloud
        .files
        .resolve(harness.user.id, &["team".to_owned()])
        .await
        .unwrap();
    let terms = ShareTerms {
        permissions: Permissions::EDITOR,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    harness
        .cloud
        .shares
        .create(
            harness.user.id,
            team.node.id,
            NewGrantee::User(bob.id),
            terms,
        )
        .await
        .unwrap();
    let doc = harness
        .cloud
        .files
        .resolve(harness.user.id, &["team".to_owned(), "doc.txt".to_owned()])
        .await
        .unwrap();
    let lock = harness
        .send("LOCK", &files("team/doc.txt"), &[], EXCLUSIVE)
        .await;
    let token = token_of(&lock);
    let files_api = &harness.cloud.files;

    let edit = Put::new(
        team.node.id,
        "doc.txt",
        blob(&harness, "bob was here").await,
    );
    assert!(matches!(
        files_api.put(bob.id, edit).await,
        Err(Error::Locked)
    ));
    assert!(matches!(
        files_api.trash(bob.id, doc.node.id).await,
        Err(Error::Locked)
    ));
    let rename = acloud_core::files::Target {
        parent_id: team.node.id,
        name: "renamed.txt".to_owned(),
        is_overwrite: false,
    };
    assert!(matches!(
        files_api.relocate(bob.id, doc.node.id, rename).await,
        Err(Error::Locked)
    ));
    let other = Put::new(team.node.id, "other.txt", blob(&harness, "free").await);
    assert!(
        files_api.put(bob.id, other).await.is_ok(),
        "a lock on one file leaves its siblings alone"
    );

    let own = Put::new(
        team.node.id,
        "doc.txt",
        blob(&harness, "alice on the web").await,
    );
    assert!(
        files_api.put(harness.user.id, own).await.is_ok(),
        "the owner of the lock may write through the web"
    );
    let by_token = Put::new(
        team.node.id,
        "doc.txt",
        blob(&harness, "bob with the token").await,
    );
    assert!(
        files_api
            .holding(vec![token])
            .put(bob.id, by_token)
            .await
            .is_ok()
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_folder_lock_stops_other_people_from_adding_members(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, _) = harness.second_user("bob").await;
    harness.send("MKCOL", &files("team"), &[], "").await;
    let team = harness
        .cloud
        .files
        .resolve(harness.user.id, &["team".to_owned()])
        .await
        .unwrap();
    let terms = ShareTerms {
        permissions: Permissions::EDITOR,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    harness
        .cloud
        .shares
        .create(
            harness.user.id,
            team.node.id,
            NewGrantee::User(bob.id),
            terms,
        )
        .await
        .unwrap();
    harness
        .send("LOCK", &files("team"), &[("depth", "infinity")], EXCLUSIVE)
        .await;
    let add = Put::new(team.node.id, "new.txt", blob(&harness, "x").await);
    assert!(matches!(
        harness.cloud.files.put(bob.id, add).await,
        Err(Error::Locked)
    ));
    assert!(matches!(
        harness
            .cloud
            .files
            .create_dir(bob.id, team.node.id, "sub")
            .await,
        Err(Error::Locked)
    ));
    assert!(
        harness
            .cloud
            .files
            .create_dir(harness.user.id, team.node.id, "sub")
            .await
            .is_ok()
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn locks_are_limited_per_user_and_die_with_their_node(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let node = harness
        .cloud
        .files
        .resolve(harness.user.id, &["a.txt".to_owned()])
        .await
        .unwrap()
        .node
        .id;
    let shared = || NewLock {
        node_id: node,
        is_exclusive: false,
        is_infinite: false,
        owner_info: "",
        timeout: 600,
    };
    for _ in 0..1000 {
        lock(&harness.cloud, harness.user.id, &shared())
            .await
            .unwrap();
    }
    assert!(matches!(
        lock(&harness.cloud, harness.user.id, &shared()).await,
        Err(Error::QuotaExceeded)
    ));
    assert_eq!(
        locks::list(&mut harness.cloud.base.connection().await.unwrap(), &[node])
            .await
            .unwrap()
            .len(),
        1000
    );
    harness
        .cloud
        .files
        .trash(harness.user.id, node)
        .await
        .unwrap();
    harness
        .cloud
        .files
        .purge(harness.user.id, node)
        .await
        .unwrap();
    assert!(
        locks::list(&mut harness.cloud.base.connection().await.unwrap(), &[node])
            .await
            .unwrap()
            .is_empty()
    );
}

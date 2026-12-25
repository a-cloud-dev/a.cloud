use acloud_core::locks::Unlocked;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, between, files};
use crate::lock_rules::{EXCLUSIVE, path, team, token_of};

#[sqlx::test(migrations = "../core/migrations")]
async fn an_editors_lock_on_a_whole_tree_lasts_an_hour_and_never_stops_the_owner(pool: PgPool) {
    let team = team(pool).await;
    let h = &team.harness;
    let bob_team = path("bob", "team");
    let lock = h
        .send_as(
            "bob",
            &team.bob.1,
            "LOCK",
            &bob_team,
            &[("depth", "infinity"), ("timeout", "Second-86400")],
            EXCLUSIVE,
        )
        .await;
    assert_eq!(lock.status, StatusCode::OK, "{}", lock.text());
    assert!(
        lock.text().contains("<d:timeout>Second-3600</d:timeout>"),
        "{}",
        lock.text()
    );
    let guard = format!("(<{}>)", token_of(&lock));
    let refreshed = h
        .send_as(
            "bob",
            &team.bob.1,
            "LOCK",
            &bob_team,
            &[("if", &guard), ("timeout", "Second-86400")],
            "",
        )
        .await;
    assert!(
        refreshed
            .text()
            .contains("<d:timeout>Second-3600</d:timeout>"),
        "renewable, still one hour"
    );

    assert_eq!(
        h.put("team/doc.txt", "owner edit").await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        h.send("MKCOL", &files("team/new"), &[], "").await.status,
        StatusCode::CREATED
    );
    let web = acloud_core::files::Put::new(team.folder, "from-web.txt", empty_blob(h).await);
    assert!(
        h.cloud.files.put(h.user.id, web).await.is_ok(),
        "the owner writes through the web as well"
    );
    let own = h
        .send_as(
            "bob",
            &team.bob.1,
            "PUT",
            &path("bob", "team/doc.txt"),
            &[],
            "bob without token",
        )
        .await;
    assert_eq!(
        own.status,
        StatusCode::LOCKED,
        "the holder still needs the token over WebDAV"
    );
    let dave_write = h
        .cloud
        .files
        .create_dir(team.dave.0, team.folder, "dave-dir")
        .await;
    assert!(
        matches!(dave_write, Err(acloud_base::Error::Locked)),
        "other people stay locked out"
    );

    let blocked = h
        .send(
            "LOCK",
            &files("team/doc.txt"),
            &[("timeout", "Second-86400")],
            EXCLUSIVE,
        )
        .await;
    assert_eq!(
        blocked.status,
        StatusCode::LOCKED,
        "locks themselves still conflict"
    );
    assert_eq!(
        h.cloud
            .locks
            .unlock(h.user.id, team.folder, None)
            .await
            .unwrap(),
        Unlocked::Released
    );
    let long = h
        .send(
            "LOCK",
            &files("team/doc.txt"),
            &[("timeout", "Second-86400")],
            EXCLUSIVE,
        )
        .await;
    assert!(
        long.text().contains("<d:timeout>Second-86400</d:timeout>"),
        "the owner keeps the long timeout"
    );
}

async fn empty_blob(harness: &Harness) -> acloud_files::blobs::StoredBlob {
    let chunks =
        futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from_static(b"x"))]);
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
async fn the_lock_body_of_an_unrelated_check_is_unchanged(pool: PgPool) {
    let team = team(pool).await;
    let lock = team
        .harness
        .send("LOCK", &files("team/doc.txt"), &[], EXCLUSIVE)
        .await;
    assert!(
        between(&lock.text(), "<d:locktoken><d:href>", "</d:href>").starts_with("opaquelocktoken:")
    );
}

use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, between, files};

const EXCLUSIVE: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype><d:owner><d:href>http://example.org/me</d:href></d:owner></d:lockinfo>"#;
const SHARED: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:shared/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockinfo>"#;

fn token_of(reply: &crate::common::Reply) -> String {
    reply
        .header("lock-token")
        .trim_matches(['<', '>'])
        .to_owned()
}

fn if_token(token: &str) -> String {
    format!("(<{token}>)")
}

#[sqlx::test(migrations = "../core/migrations")]
async fn lock_answers_with_a_token_header_and_lockdiscovery(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let lock = harness
        .send(
            "LOCK",
            &files("a.txt"),
            &[("timeout", "Second-60")],
            EXCLUSIVE,
        )
        .await;
    assert_eq!(lock.status, StatusCode::OK, "{}", lock.text());
    assert!(lock.header("lock-token").starts_with("<opaquelocktoken:"));
    let xml = lock.text();
    assert!(xml.contains("<d:timeout>Second-60</d:timeout>"));
    assert!(xml.contains("<d:lockscope><d:exclusive/></d:lockscope>"));
    assert!(xml.contains("<d:owner><d:href>http://example.org/me</d:href></d:owner>"));
    assert!(xml.contains("<d:href>/remote.php/dav/files/alice/a.txt</d:href>"));
    assert!(xml.contains(&token_of(&lock)));
    let props = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:lockdiscovery/><d:supportedlock/></d:prop></d:propfind>"#;
    let found = harness.propfind(&files("a.txt"), "0", props).await.text();
    assert!(found.contains(&token_of(&lock)) && found.contains("<d:lockentry>"));
    let plain = harness.propfind(&files(""), "1", props).await.text();
    assert!(plain.contains("<d:lockdiscovery/>"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn writes_without_the_token_are_locked_out(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let lock = harness.send("LOCK", &files("a.txt"), &[], EXCLUSIVE).await;
    let token = token_of(&lock);
    let url = files("a.txt");
    assert_eq!(
        harness.put("a.txt", "no token").await.status,
        StatusCode::LOCKED
    );
    assert_eq!(
        harness.send("DELETE", &url, &[], "").await.status,
        StatusCode::LOCKED
    );
    let target = [("destination", "/remote.php/dav/files/alice/b.txt")];
    assert_eq!(
        harness.send("MOVE", &url, &target, "").await.status,
        StatusCode::LOCKED
    );
    assert_eq!(
        harness.send("COPY", &url, &target, "").await.status,
        StatusCode::CREATED
    );
    let patch = r#"<d:propertyupdate xmlns:d="DAV:"><d:set><d:prop><z:p xmlns:z="urn:z">1</z:p></d:prop></d:set></d:propertyupdate>"#;
    assert_eq!(
        harness.send("PROPPATCH", &url, &[], patch).await.status,
        StatusCode::LOCKED
    );
    assert_eq!(harness.get_text(&url).await, "x");
    let other = harness.send("LOCK", &url, &[], EXCLUSIVE).await;
    assert_eq!(other.status, StatusCode::LOCKED);

    let guard = if_token(&token);
    let owner = harness
        .send("PUT", &url, &[("if", &guard)], "with token")
        .await;
    assert_eq!(owner.status, StatusCode::NO_CONTENT, "{}", owner.text());
    assert_eq!(harness.get_text(&url).await, "with token");
    let with_not = format!("(Not <DAV:no-lock> <{token}>)");
    assert_eq!(
        harness
            .send("PUT", &url, &[("if", &with_not)], "not")
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let corrupt = if_token(&format!("{token}x"));
    assert_eq!(
        harness
            .send("PUT", &url, &[("if", &corrupt)], "no")
            .await
            .status,
        StatusCode::PRECONDITION_FAILED
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn unlock_releases_and_old_tokens_stop_working(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let url = files("a.txt");
    let wrong = harness
        .send(
            "UNLOCK",
            &url,
            &[("lock-token", "<opaquelocktoken:nope>")],
            "",
        )
        .await;
    assert_eq!(wrong.status, StatusCode::CONFLICT, "nothing is locked");
    let lock = harness.send("LOCK", &url, &[], EXCLUSIVE).await;
    let token = token_of(&lock);
    let held = format!("<{token}>");
    assert_eq!(
        harness.send("UNLOCK", &url, &[], "").await.status,
        StatusCode::BAD_REQUEST
    );
    let unknown = [("lock-token", "<opaquelocktoken:foobar>")];
    assert_eq!(
        harness.send("UNLOCK", &url, &unknown, "").await.status,
        StatusCode::CONFLICT,
        "an unknown token must not release the lock"
    );
    assert_eq!(harness.put("a.txt", "y").await.status, StatusCode::LOCKED);
    assert_eq!(
        harness
            .send("UNLOCK", &url, &[("lock-token", &held)], "")
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let stale = if_token(&token);
    assert_eq!(
        harness
            .send("PUT", &url, &[("if", &stale)], "x")
            .await
            .status,
        StatusCode::PRECONDITION_FAILED
    );
    assert_eq!(
        harness.put("a.txt", "free again").await.status,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn shared_locks_coexist_and_conflict_with_exclusive_ones(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let url = files("a.txt");
    let first = harness.send("LOCK", &url, &[], SHARED).await;
    let second = harness.send("LOCK", &url, &[], SHARED).await;
    assert_eq!(
        (first.status, second.status),
        (StatusCode::OK, StatusCode::OK)
    );
    assert_ne!(token_of(&first), token_of(&second));
    assert!(
        first
            .text()
            .contains("<d:lockscope><d:shared/></d:lockscope>")
    );
    assert_eq!(
        harness.send("LOCK", &url, &[], EXCLUSIVE).await.status,
        StatusCode::LOCKED
    );
    assert_eq!(harness.put("a.txt", "x").await.status, StatusCode::LOCKED);
    let guard = if_token(&token_of(&second));
    assert_eq!(
        harness
            .send("PUT", &url, &[("if", &guard)], "ok")
            .await
            .status,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn collection_locks_cover_their_members_and_refresh(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("d"), &[], "").await;
    harness.put("d/f.txt", "x").await;
    let lock = harness
        .send("LOCK", &files("d"), &[("depth", "infinity")], EXCLUSIVE)
        .await;
    assert_eq!(lock.status, StatusCode::OK);
    let token = token_of(&lock);
    assert_eq!(harness.put("d/f.txt", "y").await.status, StatusCode::LOCKED);
    assert_eq!(
        harness.put("d/new.txt", "y").await.status,
        StatusCode::LOCKED
    );
    assert_eq!(
        harness.send("MKCOL", &files("d/sub"), &[], "").await.status,
        StatusCode::LOCKED
    );
    assert_eq!(
        harness.send("DELETE", &files("d"), &[], "").await.status,
        StatusCode::LOCKED
    );
    let inherited =
        r#"<d:propfind xmlns:d="DAV:"><d:prop><d:lockdiscovery/></d:prop></d:propfind>"#;
    let found = harness
        .propfind(&files("d/f.txt"), "0", inherited)
        .await
        .text();
    assert!(
        found.contains(&token)
            && found.contains("<d:lockroot><d:href>/remote.php/dav/files/alice/d</d:href>")
    );
    let guard = if_token(&token);
    assert_eq!(
        harness
            .send("PUT", &files("d/f.txt"), &[("if", &guard)], "y")
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let refresh = harness
        .send(
            "LOCK",
            &files("d/f.txt"),
            &[("if", &guard), ("timeout", "Second-900")],
            "",
        )
        .await;
    assert_eq!(refresh.status, StatusCode::OK, "{}", refresh.text());
    assert!(refresh.text().contains("<d:timeout>Second-900</d:timeout>"));
    let unknown = if_token("opaquelocktoken:nope");
    assert_eq!(
        harness
            .send("LOCK", &files("d"), &[("if", &unknown)], "")
            .await
            .status,
        StatusCode::PRECONDITION_FAILED
    );
    assert_eq!(
        harness
            .send(
                "UNLOCK",
                &files("d"),
                &[("lock-token", &format!("<{token}>"))],
                ""
            )
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        harness.send("DELETE", &files("d"), &[], "").await.status,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn locking_an_unmapped_url_creates_an_empty_file(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let url = files("fresh.txt");
    let lock = harness.send("LOCK", &url, &[], EXCLUSIVE).await;
    assert_eq!(lock.status, StatusCode::CREATED);
    assert!(lock.header("lock-token").starts_with("<opaquelocktoken:"));
    assert_eq!(harness.get_text(&url).await, "");
    let guard = if_token(&token_of(&lock));
    assert_eq!(
        harness
            .send("PUT", &url, &[("if", &guard)], "content")
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let orphan = harness
        .send("LOCK", &files("no/parent.txt"), &[], EXCLUSIVE)
        .await;
    assert_eq!(orphan.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn bad_lock_requests_and_other_users_are_handled(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let url = files("a.txt");
    assert_eq!(
        harness.send("LOCK", &url, &[], "").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        harness
            .send("LOCK", &url, &[], "<d:lockinfo xmlns:d=\"DAV:\"/>")
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        harness
            .send("LOCK", &url, &[("depth", "1")], EXCLUSIVE)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let malformed = harness.send("PUT", &url, &[("if", "garbage")], "x").await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        harness
            .send_with(None, "LOCK", &url, &[], EXCLUSIVE)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let tag = format!("<{}> ([\"stale\"])", "/remote.php/dav/files/alice/a.txt");
    assert_eq!(
        harness.send("PUT", &url, &[("if", &tag)], "x").await.status,
        StatusCode::PRECONDITION_FAILED
    );
    assert_eq!(between(&harness.get_text(&url).await, "", "\n"), "x");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_token_counts_for_a_name_sent_as_it_is_written(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("%C3%9Cbersicht.txt", "x").await;
    let url = files("%C3%9Cbersicht.txt");
    let lock = harness.send("LOCK", &url, &[], EXCLUSIVE).await;
    let token = token_of(&lock);
    let raw = "https://cloud.test/remote.php/dav/files/alice/Übersicht.txt";

    let guard = format!("<{raw}> (<{token}>)");
    let kept = harness.send("PUT", &url, &[("if", &guard)], "two").await;
    assert_eq!(kept.status, StatusCode::NO_CONTENT, "{}", kept.text());

    let stale = format!("<{raw}> ([\"stale\"])");
    let refused = harness.send("PUT", &url, &[("if", &stale)], "no").await;
    assert_eq!(refused.status, StatusCode::PRECONDITION_FAILED);
    assert_eq!(harness.get_text(&url).await, "two");
}

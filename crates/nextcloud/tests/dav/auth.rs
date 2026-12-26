use crate::common::{Harness, basic, files};
use acloud_core::users::UserUpdate;
use axum::http::StatusCode;
use sqlx::PgPool;

#[sqlx::test(migrations = "../core/migrations")]
async fn requests_without_credentials_are_challenged(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .send_with(None, "PROPFIND", &files(""), &[("depth", "0")], "")
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        reply.header("www-authenticate"),
        "Basic realm=\"a.cloud\", charset=\"UTF-8\""
    );
    assert!(
        reply
            .text()
            .contains("<s:exception>Sabre\\DAV\\Exception\\NotAuthenticated</s:exception>")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn bearer_tokens_are_refused(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let bearer = format!("Bearer {}", harness.secret);
    let reply = harness
        .send_with(Some(&bearer), "GET", &files("x"), &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        reply.header("www-authenticate"),
        "Basic realm=\"a.cloud\", charset=\"UTF-8\""
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn app_tokens_and_passwords_both_authenticate(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let by_password = basic("alice", crate::common::PASSWORD);
    let reply = harness
        .send_with(
            Some(&by_password),
            "PROPFIND",
            &files(""),
            &[("depth", "0")],
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    let reply = harness
        .send("PROPFIND", &files(""), &[("depth", "0")], "")
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn repeated_failures_are_throttled(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let wrong = basic("alice", "not the password");
    let url = files("x");
    let attempts = (0..10).map(|_| harness.send_with(Some(&wrong), "GET", &url, &[], ""));
    for reply in futures_util::future::join_all(attempts).await {
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    }
    let blocked = harness
        .send_with(Some(&wrong), "GET", &files("x"), &[], "")
        .await;
    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(blocked.text().contains("TooManyRequests"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn another_users_paths_are_hidden(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.second_user("bob").await;
    let reply = harness
        .send(
            "PROPFIND",
            "/remote.php/dav/files/bob/",
            &[("depth", "0")],
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    let reply = harness
        .send("PUT", "/remote.php/dav/files/bob/x.txt", &[], "data")
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    let reply = harness
        .send(
            "PROPFIND",
            "/remote.php/dav/principals/users/bob/",
            &[("depth", "0")],
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn another_users_uploads_folder_is_forbidden(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.second_user("bob").await;
    let reply = harness
        .send("MKCOL", "/remote.php/dav/uploads/bob/chunking-42", &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn options_advertises_dav_without_credentials(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .send_with(None, "OPTIONS", "/remote.php/dav/files/alice/", &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.header("dav"), "1, 2, 3");
    assert!(reply.header("allow").contains("PROPFIND"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn unknown_methods_get_405_with_allow(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness.send("FROBNICATE", &files("x"), &[], "").await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(reply.header("allow").contains("MKCOL"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn disabled_users_are_locked_out(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, secret) = harness.second_user("bob").await;
    let update = acloud_core::users::UserUpdate {
        display_name: bob.display_name.clone(),
        email: None,
        is_admin: true,
        is_disabled: true,
        quota_bytes: None,
    };
    harness
        .cloud
        .users
        .update(&acloud_core::iam::By::System("test"), bob.id, &update)
        .await
        .unwrap();
    let reply = harness
        .send_with(
            Some(&basic("bob", &secret)),
            "PROPFIND",
            "/remote.php/dav/files/bob/",
            &[("depth", "0")],
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn anonymous_head_of_the_dav_root_is_challenged_for_basic(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .send_with(None, "HEAD", "/remote.php/dav", &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert!(
        reply
            .header("www-authenticate")
            .to_lowercase()
            .contains("basic")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_address_opens_the_files_of_its_owner_only(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let address = "alice@example.org";
    let users = &harness.cloud.users;
    let update = UserUpdate {
        display_name: "Alice".to_owned(),
        email: Some(address.to_owned()),
        is_admin: true,
        is_disabled: false,
        quota_bytes: None,
    };
    let (_, eves) = harness.second_user(address).await;
    users
        .update(
            &acloud_core::iam::By::System("test"),
            harness.user.id,
            &update,
        )
        .await
        .unwrap();
    harness.put("mine.txt", "of alice").await;

    let owner = harness
        .send_as(address, &harness.secret, "GET", &files("mine.txt"), &[], "")
        .await;
    let other = harness
        .send_as(address, &eves, "GET", &files("mine.txt"), &[], "")
        .await;

    assert_eq!(
        (owner.status, owner.text()),
        (StatusCode::OK, "of alice".to_owned())
    );
    assert_eq!(other.status, StatusCode::UNAUTHORIZED);
}

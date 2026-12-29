use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use laravel::testing::prelude::*;
use std::net::SocketAddr;
use tower::ServiceExt;

use crate::second_factor::helpers::{cloud, enrol};
use crate::support;

async fn send(router: &Router, request: axum::http::request::Builder) -> StatusCode {
    let mut request = request.body(axum::body::Body::empty()).expect("request");
    let address: SocketAddr = "198.51.100.7:50000".parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(address));
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    drop(response.into_body().collect().await);

    status
}

fn propfind(login: &str, secret: &str) -> axum::http::request::Builder {
    Request::builder()
        .method("PROPFIND")
        .uri(format!("/remote.php/dav/files/{login}/"))
        .header("authorization", support::basic(login, secret))
        .header("depth", "0")
}

fn ocs(login: &str, secret: &str) -> axum::http::request::Builder {
    Request::get("/ocs/v2.php/cloud/user?format=json")
        .header("authorization", support::basic(login, secret))
        .header("ocs-apirequest", "true")
}

async fn router(app: &Application) -> Router {
    app.boot().await.expect("boot");
    let cloud = cloud(app).await;

    app::http::server::router(app, &cloud)
}

async fn statuses(router: &Router, login: &str, secret: &str) -> (StatusCode, StatusCode) {
    (
        send(router, propfind(login, secret)).await,
        send(router, ocs(login, secret)).await,
    )
}

#[laravel::test(app = support::app)]
async fn with_two_factor_only_app_passwords_work_for_webdav_and_ocs(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let app_password = support::app_password(&app, &account).await;
    let router = router(&app).await;
    let accepted = (StatusCode::MULTI_STATUS, StatusCode::OK);
    let refused = (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED);
    assert_eq!(
        statuses(&router, "alice", support::PASSWORD).await,
        accepted
    );

    enrol(&app, &account).await;

    assert_eq!(statuses(&router, "alice", support::PASSWORD).await, refused);
    assert_eq!(statuses(&router, "alice", &app_password).await, accepted);
}

#[laravel::test(app = support::app)]
async fn an_administrator_reset_gives_the_password_back_to_webdav(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let account = support::member(&app, "alice", false).await;
    enrol(&app, &account).await;
    let router = router(&app).await;
    assert_eq!(
        send(&router, propfind("alice", support::PASSWORD)).await,
        StatusCode::UNAUTHORIZED
    );

    app.delete(format!("/admin/users/{}/second-factor", account.user.id))
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/sso")
        .await
        .assert_redirect_back();

    assert!(
        !cloud(&app)
            .await
            .identity
            .factors
            .has_factor(account.user.id)
            .await
            .expect("factor")
    );
    assert_eq!(
        send(&router, propfind("alice", support::PASSWORD)).await,
        StatusCode::MULTI_STATUS
    );
    let member = support::member(&app, "bob", false).await;
    app.delete(format!("/admin/users/{}/second-factor", account.user.id))
        .acting_as(&member)
        .with_session(support::confirmed())
        .await
        .assert_forbidden();
}

async fn warm(router: &Router, login: &str) {
    assert_eq!(
        send(router, propfind(login, support::PASSWORD)).await,
        StatusCode::MULTI_STATUS
    );
}

async fn refused_now(router: &Router, login: &str) {
    assert_eq!(
        send(router, propfind(login, support::PASSWORD)).await,
        StatusCode::UNAUTHORIZED
    );
}

#[laravel::test(app = support::app)]
async fn a_password_cached_by_webdav_is_refused_at_once_when_the_person_turns_two_factor_on(
    app: Application,
) {
    let alice = support::member(&app, "alice", false).await;
    let router = router(&app).await;
    warm(&router, "alice").await;
    warm(&router, "alice").await;

    enrol(&app, &alice).await;

    refused_now(&router, "alice").await;
}

#[laravel::test(app = support::app)]
async fn a_cached_password_is_refused_at_once_when_the_administrator_requires_two_factor(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    support::member(&app, "bob", false).await;
    let router = router(&app).await;
    warm(&router, "bob").await;
    warm(&router, "bob").await;
    enrol(&app, &admin).await;

    app.put("/admin/sso/settings")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .json(serde_json::json!({ "ssoOnly": false, "twoFactorPolicy": "all" }))
        .await
        .assert_redirect();

    refused_now(&router, "bob").await;
}

#[laravel::test(app = support::app)]
async fn a_cached_password_is_refused_at_once_when_a_passkey_is_the_only_factor(app: Application) {
    support::member(&app, "carol", false).await;
    let router = router(&app).await;
    warm(&router, "carol").await;
    let session = crate::second_factor::helpers::password_login(&app, "carol").await;
    let mut authenticator = webauthn_authenticator_rs::softpasskey::SoftPasskey::new(true);

    crate::second_factor::passkeys::register(&app, &session, &mut authenticator, "Laptop")
        .await
        .assert_redirect_back();

    refused_now(&router, "carol").await;
}

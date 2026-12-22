#![expect(clippy::expect_used)]

use crate::support;
use std::net::SocketAddr;

use acloud_core::Cloud;
use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use laravel::testing::prelude::*;
use tower::ServiceExt;

fn fresh() -> serde_json::Value {
    serde_json::json!({ "identity": { "confirmed": acloud_core::secret::unix_now() } })
}

async fn router(app: &Application) -> Router {
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;

    app::http::server::router(app, &cloud)
}

async fn send(
    router: &Router,
    request: axum::http::request::Builder,
    peer: &str,
    body: &str,
) -> (StatusCode, String) {
    let mut request = request
        .body(axum::body::Body::from(body.to_owned()))
        .expect("request");
    let address: SocketAddr = format!("{peer}:50000").parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(address));
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();

    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[laravel::test(app = support::app)]
async fn login_flow_v2_ends_with_a_working_webdav_request(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let router = router(&app).await;

    let (status, started) = send(
        &router,
        Request::post("/index.php/login/v2").header("user-agent", "Nextcloud-android"),
        "198.51.100.5",
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let flow: serde_json::Value = serde_json::from_str(&started).expect("json");
    let poll = flow["poll"]["token"].as_str().expect("poll").to_owned();
    let login_token = flow["login"]
        .as_str()
        .expect("login")
        .rsplit('/')
        .next()
        .expect("token")
        .to_owned();

    let pending = Request::post("/index.php/login/v2/poll")
        .header("content-type", "application/x-www-form-urlencoded");
    let (status, _) = send(&router, pending, "198.51.100.5", &format!("token={poll}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    app.post(format!("/login/flow/{login_token}"))
        .acting_as(&account)
        .with_session(fresh())
        .await
        .assert_redirect();

    let approved = Request::post("/index.php/login/v2/poll")
        .header("content-type", "application/x-www-form-urlencoded");
    let (status, body) = send(&router, approved, "198.51.100.5", &format!("token={poll}")).await;
    assert_eq!(status, StatusCode::OK);
    let credentials: serde_json::Value = serde_json::from_str(&body).expect("json");
    let authorization = support::basic(
        credentials["loginName"].as_str().expect("login"),
        credentials["appPassword"].as_str().expect("password"),
    );

    let propfind = Request::builder()
        .method("PROPFIND")
        .uri("/remote.php/dav/files/alice/")
        .header("authorization", authorization)
        .header("depth", "0");
    let (status, _) = send(&router, propfind, "198.51.100.5", "").await;
    assert_eq!(status, StatusCode::MULTI_STATUS);
}

async fn failed_dav_login(router: &Router, peer: &str, forwarded: &str) -> StatusCode {
    let request = Request::builder()
        .method("PROPFIND")
        .uri("/remote.php/dav/files/alice/")
        .header("authorization", support::basic("alice", "wrong password"))
        .header("x-forwarded-for", forwarded);

    send(router, request, peer, "").await.0
}

#[laravel::test(app = support::app)]
async fn a_forged_forwarded_header_from_an_untrusted_peer_does_not_escape_the_webdav_throttle(
    app: Application,
) {
    support::member(&app, "alice", false).await;
    let router = router(&app).await;
    for attempt in 0..10 {
        let status =
            failed_dav_login(&router, "203.0.113.9", &format!("198.51.100.{attempt}")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    let status = failed_dav_login(&router, "203.0.113.9", "198.51.100.250").await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[laravel::test(app = support::app)]
async fn a_trusted_proxy_attributes_failures_to_the_forwarded_client(app: Application) {
    support::member(&app, "alice", false).await;
    let router = router(&app).await;
    for _ in 0..10 {
        failed_dav_login(&router, "10.0.0.7", "198.51.100.1").await;
    }

    assert_eq!(
        failed_dav_login(&router, "10.0.0.7", "198.51.100.1").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        failed_dav_login(&router, "10.0.0.7", "198.51.100.2").await,
        StatusCode::UNAUTHORIZED
    );
}

#[laravel::test(app = support::app)]
async fn webdav_refuses_the_names_nextcloud_forbids(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &account).await;
    let router = router(&app).await;

    for name in [".htaccess", ".HTACCESS", "movie.part", "movie.filepart"] {
        let request = Request::builder()
            .method("PUT")
            .uri(format!("/remote.php/dav/files/alice/{name}"))
            .header("authorization", support::basic("alice", &secret));
        let (status, _) = send(&router, request, "198.51.100.5", "data").await;

        assert!(status.is_client_error(), "{name} answered {status}");
    }
}

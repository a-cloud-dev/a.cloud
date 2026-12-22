#![expect(clippy::expect_used)]

use std::net::SocketAddr;

use acloud_core::Cloud;
use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tower::ServiceExt;

pub async fn router(app: &Application) -> Router {
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;
    app::http::server::router(app, &cloud)
}

pub async fn send(
    router: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Vec<u8>,
    kind: &str,
) -> (StatusCode, Vec<u8>) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", kind);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let mut request = builder.body(axum::body::Body::from(body)).expect("request");
    let peer: SocketAddr = "198.51.100.9:50000".parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    (
        status,
        response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes()
            .to_vec(),
    )
}

pub async fn json_call(
    router: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let (status, bytes) = send(
        router,
        method,
        path,
        token,
        body.to_string().into_bytes(),
        "application/json",
    )
    .await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

pub async fn sign_in(router: &Router, user: &str) -> String {
    let (_, body) = json_call(
        router,
        "POST",
        "/_matrix/client/v3/login",
        None,
        json!({
            "type": "m.login.password",
            "identifier": { "type": "m.id.user", "user": user },
            "password": crate::support::PASSWORD,
        }),
    )
    .await;
    body["access_token"].as_str().expect("token").to_owned()
}

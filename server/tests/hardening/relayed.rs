use std::net::{IpAddr, SocketAddr};

use acloud_base::relayed;
use acloud_core::Cloud;
use acloud_core::testing::aging::known_places;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use laravel::testing::prelude::*;
use tower::ServiceExt;

use crate::support;

const STRANGE_PROXY: &str = "172.18.0.1";

async fn sync(app: &Application, secret: &str, forwarded: Option<&str>) -> StatusCode {
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;
    let router = app::http::server::router(app, &cloud);
    let mut request = Request::builder()
        .method("PROPFIND")
        .uri("/remote.php/dav/files/alice/")
        .header("authorization", support::basic("alice", secret))
        .header("depth", "0");
    if let Some(forwarded) = forwarded {
        request = request.header("x-forwarded-for", forwarded);
    }
    let mut request = request.body(Body::empty()).expect("request");
    let peer: SocketAddr = format!("{STRANGE_PROXY}:40000").parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(peer));
    router.oneshot(request).await.expect("response").status()
}

#[laravel::test(app = support::app)]
async fn behind_a_proxy_nobody_trusts_no_network_becomes_known(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &account).await;
    let cloud = app.resolve::<Cloud>().await;

    let relayed = sync(&app, &secret, Some("203.0.113.9")).await;
    assert_eq!(relayed, StatusCode::MULTI_STATUS);
    assert_eq!(known_places(&cloud.db).await.expect("places"), 0);

    let other = support::app_password(&app, &account).await;
    let direct = sync(&app, &other, None).await;
    assert_eq!(direct, StatusCode::MULTI_STATUS);
    assert_eq!(known_places(&cloud.db).await.expect("places"), 1);
}

#[laravel::test(app = support::app)]
async fn the_health_page_says_that_the_proxy_is_not_trusted(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let proxy: IpAddr = STRANGE_PROXY.parse().expect("address");

    for (relay, status) in [(Some(proxy), "warning"), (None, "ok")] {
        let request = app.get("/admin/health").acting_as(&admin);
        let response = relayed::through(relay, async { request.await }).await;
        let page = response.assert_ok().assert_inertia();
        let checks = page.prop("checks").expect("checks").clone();
        let found = checks.as_array().expect("list").iter();
        let forwarding = found
            .filter(|check| check["id"] == "forwarding")
            .map(|check| check["status"].clone())
            .collect::<Vec<_>>();
        assert_eq!(forwarding, [status]);
    }
}

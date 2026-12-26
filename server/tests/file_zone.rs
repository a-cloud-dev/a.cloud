#![expect(clippy::expect_used)]

use acloud_core::iam::By;
use std::net::SocketAddr;

use crate::support;
use acloud_core::Cloud;
use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use app::http::server::file_zone::gives_files;
use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use laravel::Application;
use tower::ServiceExt;

const NO_FILES: &[&str] = &[
    "/",
    "/up",
    "/204",
    "/.well-known/*",
    "/about/*",
    "/account",
    "/account/agents/*",
    "/account/apps/*",
    "/account/avatar",
    "/account/identities/*",
    "/account/notices/*",
    "/account/notifications",
    "/account/openers",
    "/account/password",
    "/account/profile",
    "/account/security/*",
    "/account/sessions/*",
    "/account/sso/*",
    "/account/start-page",
    "/account/theme",
    "/admin/*",
    "/ai/*",
    "/apps/notifications/*",
    "/apps/{plugin}",
    "/apps/{plugin}/bundle/*",
    "/apps/{plugin}/live/*",
    "/apps/{plugin}/logo/*",
    "/apps/{plugin}/watch/*",
    "/apps/{plugin}/{*path}",
    "/auth/*",
    "/avatar/*",
    "/avatars/*",
    "/cloud/*",
    "/core/apppassword",
    "/core/autocomplete/*",
    "/core/getapppassword",
    "/home",
    "/hooks/*",
    "/instance/logo",
    "/invite/*",
    "/login/*",
    "/logout",
    "/news/*",
    "/notifications/*",
    "/plugin-assets/*",
    "/plugin-realm",
    "/plugin-surface/*",
    "/plugins/*",
    "/search/*",
    "/setup",
    "/status.php",
    "/store/*",
    "/_workflow/resume",
    "/{fallback}",
];

fn without_nextcloud_root(uri: &str) -> &str {
    let uri = uri.strip_prefix("/index.php").unwrap_or(uri);
    ["/ocs/v1.php", "/ocs/v2.php"]
        .into_iter()
        .find_map(|root| uri.strip_prefix(root))
        .unwrap_or(uri)
}

fn is_listed(uri: &str) -> bool {
    let uri = without_nextcloud_root(uri);
    let uri = if uri.is_empty() { "/" } else { uri };
    NO_FILES.iter().any(|entry| match entry.strip_suffix("/*") {
        Some(root) => uri
            .strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
        None => uri == *entry,
    })
}

#[laravel::test(app = support::app)]
async fn every_route_has_a_decision_about_files(app: Application) {
    app.boot().await.expect("boot");
    let uris: Vec<&str> = app
        .routes()
        .iter()
        .map(|route| route.uri.as_str())
        .collect();
    assert!(uris.len() > 150, "{uris:?}");
    let undecided: Vec<&&str> = uris
        .iter()
        .filter(|uri| !gives_files(uri) && !is_listed(uri))
        .collect();
    assert!(
        undecided.is_empty(),
        "say in server/src/http/server/file_zone.rs or here whether these give files: {undecided:#?}"
    );
}

fn guarded_app() -> Application {
    support::app_with_envs([
        ("ACLOUD_TRUST_ZONE_HEADER", "true"),
        ("TRUSTED_PROXIES", "10.0.0.1"),
    ])
}

async fn keep_files_in_the_vpn(cloud: &Cloud) {
    let files = ExposurePolicy {
        target_kind: TargetKind::App,
        target_id: "files".to_owned(),
        min_zone_id: "vpn".to_owned(),
        outside_ui: OutsideUi::Lock,
        mask_metadata: false,
        allow_cross_zone_write_only: false,
    };
    cloud
        .access
        .save_policies(&By::System("test"), &[files])
        .await
        .expect("policy");
}

async fn status(
    router: &Router,
    (method, path): (&str, &str),
    login: &str,
    (peer, zone): (&str, Option<&str>),
) -> StatusCode {
    let peer: SocketAddr = format!("{peer}:50000").parse().expect("peer");
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "cloud.test")
        .header("depth", "0")
        .header("ocs-apirequest", "true")
        .header("authorization", login)
        .extension(ConnectInfo(peer));
    if let Some(zone) = zone {
        request = request.header("x-acloud-zone", zone);
    }
    let request = request.body(Body::empty()).expect("request");
    router
        .clone()
        .oneshot(request)
        .await
        .expect("response")
        .status()
}

const PROXY: &str = "10.0.0.1";
const STRANGER: &str = "203.0.113.9";

async fn shut_outside(router: &Router, door: (&str, &str), login: &str) {
    for from in [
        (PROXY, None),
        (PROXY, Some("public")),
        (STRANGER, Some("vpn")),
        (STRANGER, Some("admin")),
    ] {
        let answer = status(router, door, login, from).await;
        assert_eq!(answer, StatusCode::FORBIDDEN, "{door:?} {from:?}");
    }
}

#[laravel::test(app = guarded_app)]
async fn files_stay_in_their_zone_on_every_way_to_them(app: Application) {
    let ann = support::member(&app, "ann", false).await;
    let secret = support::app_password(&app, &ann).await;
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;
    keep_files_in_the_vpn(&cloud).await;
    let router = app::http::server::router(&app, &cloud);
    let login = support::basic(&ann.user.username, &secret);
    let home = format!("/remote.php/dav/files/{}/", ann.user.username);
    let doors = [
        ("PROPFIND", home.as_str()),
        ("SEARCH", "/remote.php/dav/"),
        ("GET", "/ocs/v2.php/apps/files_sharing/api/v1/shares"),
        ("GET", "/ocs/v2.php/search/providers"),
        ("GET", "/ocs/v2.php/search/providers/files/search?term=a"),
        ("GET", "/index.php/core/preview.png?fileId=1"),
        ("GET", "/s/nothing"),
        ("GET", "/files/1/content"),
    ];

    for door in doors {
        shut_outside(&router, door, &login).await;
    }
    let inside = (PROXY, Some("vpn"));
    let dav = status(&router, ("PROPFIND", &home), &login, inside).await;
    assert_eq!(dav, StatusCode::MULTI_STATUS);
    let shares = ("GET", "/ocs/v2.php/apps/files_sharing/api/v1/shares");
    assert_eq!(
        status(&router, shares, &login, inside).await,
        StatusCode::OK
    );
    let user = ("GET", "/ocs/v2.php/cloud/user");
    let outside = (STRANGER, None);
    assert_eq!(status(&router, user, &login, outside).await, StatusCode::OK);
}

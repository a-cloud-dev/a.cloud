#![expect(clippy::expect_used)]

use crate::support;
use acloud_base::Ask;
use acloud_base::audit::{Filter, search};
use acloud_core::Cloud;
use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_core::iam::By;
use app::support::Account;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use laravel::testing::prelude::*;
use tower::ServiceExt;

const DAV_METHODS: [&str; 6] = ["GET", "PUT", "DELETE", "OPTIONS", "PROPFIND", "MKCOL"];
const DAV_PATHS: [&str; 6] = [
    "/remote.php/dav",
    "/remote.php/dav/",
    "/remote.php/dav/files/ann/",
    "/remote.php/webdav",
    "/remote.php/webdav/",
    "/remote.php/webdav/a.txt",
];
const NEAR_MISSES: [(&str, &str); 4] = [
    ("GET", "/ocs/v1.php/nothing/here"),
    ("GET", "/index.php/nothing"),
    ("DELETE", "/status.php"),
    ("GET", "/login/v2/poll"),
];

fn with_numbers(path: &str) -> String {
    path.split('/')
        .map(|part| if part.starts_with('{') { "1" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

fn doors() -> Vec<(&'static str, String)> {
    let routes = acloud_api::ROUTES
        .iter()
        .filter(|route| route.table == "nextcloud")
        .map(|route| (route.method, with_numbers(route.path)));
    let dav = DAV_METHODS
        .iter()
        .flat_map(|method| DAV_PATHS.map(|path| (*method, path.to_owned())));
    let misses = NEAR_MISSES.map(|(method, path)| (method, path.to_owned()));

    routes.chain(dav).chain(misses).collect()
}

async fn switch(app: &Application, admin: &Account, on: bool) {
    app.put("/admin/settings")
        .acting_as(admin)
        .json(json!({
            "name": "Acme", "language": "en", "startPage": "home",
            "linksEnabled": true, "linkExpiryDays": 0, "linkPasswordRequired": false,
            "nextcloudClients": on
        }))
        .await
        .assert_redirect();
}

async fn ask(router: &Router, door: &(&str, String), login: Option<&str>) -> (StatusCode, usize) {
    let mut request = Request::builder()
        .method(door.0)
        .uri(&door.1)
        .header("host", "cloud.test")
        .header("depth", "0")
        .header("ocs-apirequest", "true");
    if let Some(login) = login {
        request = request.header("authorization", login);
    }
    let request = request.body(Body::empty()).expect("request");
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, body.len())
}

async fn all_shut(router: &Router, doors: &[(&'static str, String)], login: Option<&str>) {
    let mut open = Vec::new();
    for door in doors {
        let answer = ask(router, door, login).await;
        if answer != (StatusCode::NOT_FOUND, 0) {
            open.push((door, answer));
        }
    }
    assert!(open.is_empty(), "{open:#?}");
}

async fn keep_files_out_of_reach(cloud: &Cloud) {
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

async fn recorded(cloud: &Cloud) -> usize {
    let mut connection = cloud.connection().await.expect("connection");
    let page = search(&mut connection, &Filter::default(), &Ask::first(100)).await;
    page.expect("events").items.len()
}

struct Clients {
    admin: Account,
    cloud: Cloud,
    router: Router,
    login: String,
}

async fn clients(app: &Application) -> Clients {
    let admin = support::member(app, "root", true).await;
    let ann = support::member(app, "ann", false).await;
    let secret = support::app_password(app, &ann).await;
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;
    Clients {
        admin,
        router: app::http::server::router(app, &cloud),
        cloud: Cloud::clone(&cloud),
        login: support::basic("ann", &secret),
    }
}

async fn answers_of(clients: &Clients) -> [StatusCode; 2] {
    let user = ("GET", "/ocs/v2.php/cloud/user".to_owned());
    let home = ("PROPFIND", "/remote.php/dav/files/ann/".to_owned());
    [
        ask(&clients.router, &user, Some(&clients.login)).await.0,
        ask(&clients.router, &home, Some(&clients.login)).await.0,
    ]
}

#[laravel::test(app = support::app)]
async fn no_door_of_nextcloud_clients_opens_while_they_are_off(app: Application) {
    let clients = clients(&app).await;
    switch(&app, &clients.admin, false).await;
    let before = recorded(&clients.cloud).await;
    let wrong = support::basic("ann", "wrong");
    let all = doors();
    assert!(all.len() > 120, "{}", all.len());

    for login in [None, Some(wrong.as_str()), Some(clients.login.as_str())] {
        all_shut(&clients.router, &all, login).await;
    }
    assert_eq!(recorded(&clients.cloud).await, before);

    keep_files_out_of_reach(&clients.cloud).await;
    all_shut(&clients.router, &all, None).await;
}

#[laravel::test(app = support::app)]
async fn the_same_app_password_opens_again_once_they_are_on(app: Application) {
    let clients = clients(&app).await;
    let open = [StatusCode::OK, StatusCode::MULTI_STATUS];
    assert_eq!(answers_of(&clients).await, open);

    switch(&app, &clients.admin, false).await;
    assert_eq!(answers_of(&clients).await, [StatusCode::NOT_FOUND; 2]);

    switch(&app, &clients.admin, true).await;
    assert_eq!(answers_of(&clients).await, open);
}

#[laravel::test(app = support::app)]
async fn the_web_goes_on_while_nextcloud_clients_are_off(app: Application) {
    let admin = support::member(&app, "root", true).await;
    support::app_password(&app, &admin).await;
    let pages: Vec<&str> = acloud_api::ROUTES
        .iter()
        .filter(|route| route.method == "GET" && !route.path.contains('{'))
        .filter(|route| route.table == "pages" || route.table == "http")
        .map(|route| route.path)
        .collect();
    assert!(pages.len() > 25, "{pages:?}");
    let mut before = Vec::new();
    for page in &pages {
        let answer = app.get(*page).acting_as(&admin).await;
        before.push((*page, answer.status()));
    }

    switch(&app, &admin, false).await;

    let mut after = Vec::new();
    for page in &pages {
        let answer = app.get(*page).acting_as(&admin).await;
        after.push((*page, answer.status()));
    }
    assert_eq!(after, before);
    app.get("/up").await.assert_ok();
    let cloud = app.resolve::<Cloud>().await;
    let kept = cloud.tokens.list(admin.user.id).await.expect("tokens");
    assert_eq!(kept.len(), 1);
    app.get("/account/apps")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("test client");
}

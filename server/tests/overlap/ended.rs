use acloud_core::testing::holds::{end_sign_ins, hold_forgotten};
use acloud_core::{Cloud, CloudConfig};
use serde_json::json;

use crate::client::Request;
use crate::overlap::held::{Cookies, Held, is_let_in, sign_in, started};
use crate::running::{PASSWORD, Running};

const SESSION: &str = "acloud_session";
const NEW_PASSWORD: &str = "another horse battery";
const NO_PICTURE: &str = "this is not a picture";
const UNDER_WAY: std::time::Duration = std::time::Duration::from_secs(2);
const NOBODY: &str = r#"{"login":"nobody","password":"nothing at all"}"#;

async fn writer(server: &Running) -> (Cloud, i64) {
    let url = server
        .environment
        .iter()
        .find(|(name, _)| *name == "DATABASE_URL")
        .map(|(_, url)| url.clone())
        .expect("the database of the test");
    let config = CloudConfig {
        database_url: url,
        data: std::env::temp_dir(),
        max_connections: 2,
        app_key: "a key only of the tests".to_owned(),
    };
    let cloud = Cloud::open(&config).await.expect("a writer");
    let root = cloud.users.find_by_username("root").await.expect("root").id;
    (cloud, root)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_ends_after_the_sign_out_does_not_bring_the_sign_in_back() {
    let mut server = started().await;
    let before = sign_in(&mut server).await;
    let held = Held::open(&server, "/account/avatar", NO_PICTURE).await;

    assert_eq!(server.send(Request::post("/logout")).await.0, 302);

    assert_eq!(held.end().await.status, 422);
    assert!(!is_let_in(&mut server, &before).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_ends_after_the_password_changed_does_not_bring_the_old_sign_in_back() {
    let mut server = started().await;
    let before = sign_in(&mut server).await;
    let held = Held::open(&server, "/account/avatar", NO_PICTURE).await;

    let change = Request::new("PUT", "/account/password")
        .json(&json!({"currentPassword": PASSWORD, "newPassword": NEW_PASSWORD}));
    assert_eq!(server.send(change).await.0, 302);

    assert_eq!(held.end().await.status, 422);
    assert!(!is_let_in(&mut server, &before).await);
    let after = server.cookies.clone();
    assert!(is_let_in(&mut server, &after).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_ends_after_a_new_second_factor_does_not_bring_the_old_sign_in_back() {
    let mut server = started().await;
    let before = sign_in(&mut server).await;
    let (cloud, root) = writer(&server).await;
    let held = Held::open(&server, "/account/avatar", NO_PICTURE).await;

    cloud
        .identity
        .passkeys
        .add(root, b"credential", "Laptop", "{}")
        .await
        .expect("a passkey");

    assert_eq!(held.end().await.status, 422);
    assert!(!is_let_in(&mut server, &before).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_ends_after_all_others_were_ended_does_not_bring_its_sign_in_back() {
    let mut server = started().await;
    let other = sign_in(&mut server).await;
    let held = Held::open(&server, "/account/avatar", NO_PICTURE).await;
    let here = sign_in(&mut server).await;

    assert_eq!(
        server
            .send(Request::new("DELETE", "/account/sessions"))
            .await
            .0,
        302
    );

    assert_eq!(held.end().await.status, 422);
    assert!(!is_let_in(&mut server, &other).await);
    assert!(is_let_in(&mut server, &here).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_id_a_guest_had_before_the_sign_in_never_opens_the_account() {
    let mut server = started().await;
    server.cookies.clear();
    assert_eq!(server.send(Request::get("/login")).await.0, 200);
    let guest = server.cookies.clone();
    let held = Held::open(&server, "/login", NOBODY).await;

    let request = Request::post("/login").json(&json!({"login": "root", "password": PASSWORD}));
    assert_eq!(server.send(request).await.0, 302);

    assert_eq!(held.end().await.status, 422);
    assert!(!is_let_in(&mut server, &guest).await);
    let after = server.cookies.clone();
    assert!(is_let_in(&mut server, &after).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remembered_sign_in_that_opened_only_a_public_page_ends_with_all_others() {
    let mut server = started().await;
    sign_in(&mut server).await;
    server.cookies.retain(|(name, _)| name != SESSION);
    server.send(Request::get("/login")).await;
    let mut quiet = server.cookies.clone();
    quiet.retain(|(name, _)| name == SESSION);
    let here = sign_in(&mut server).await;

    assert_eq!(
        server
            .send(Request::new("DELETE", "/account/sessions"))
            .await
            .0,
        302
    );

    assert!(!is_let_in(&mut server, &quiet).await);
    assert!(is_let_in(&mut server, &here).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ended_sign_in_is_a_guest_on_public_pages_too() {
    let mut server = started().await;
    let other = sign_in(&mut server).await;
    let here = sign_in(&mut server).await;
    assert!(is_greeted(&mut server, &other).await);

    let ended = server.send(Request::new("DELETE", "/account/sessions"));
    assert_eq!(ended.await.0, 302);

    assert!(!is_greeted(&mut server, &other).await);
    assert!(is_greeted(&mut server, &here).await);
}

async fn is_greeted(server: &mut Running, cookies: &Cookies) -> bool {
    let kept = std::mem::replace(&mut server.cookies, cookies.clone());
    let (status, page) = server.send(Request::get("/no/such/page")).await;
    server.cookies = kept;
    assert_eq!(status, 404);
    page.contains("\"username\":\"root\"") || page.contains("&quot;username&quot;:&quot;root&quot;")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remembered_sign_in_that_opens_while_all_are_ended_is_not_listed() {
    let mut server = started().await;
    sign_in(&mut server).await;
    server.cookies.retain(|(name, _)| name != SESSION);
    let (cloud, root) = writer(&server).await;
    let ending = hold_forgotten(&cloud.db, root).await.expect("begun");

    let (answer, ()) = tokio::join!(server.send(Request::get("/no/such/page")), async {
        tokio::time::sleep(UNDER_WAY).await;
        end_sign_ins(ending, root).await.expect("ended");
    });

    assert_eq!(answer.0, 404);
    assert!(!answer.1.contains("\"username\":\"root\""));
    let opened = server.cookies.clone();
    assert!(!is_let_in(&mut server, &opened).await);
    let listed = cloud.identity.sessions.list(root).await.expect("sign-ins");
    assert!(listed.is_empty());
}

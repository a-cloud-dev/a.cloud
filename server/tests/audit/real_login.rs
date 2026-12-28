use laravel::testing::prelude::*;
use serde_json::json;

use crate::audit::events::events;
use crate::support;

#[laravel::test(app = support::app)]
async fn browser_actions_after_a_real_sign_in_name_the_actor_and_the_object(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let root = cloud
        .files()
        .root(admin.user.id)
        .await
        .expect("root")
        .node
        .id;
    let folder = cloud
        .files()
        .create_dir(admin.user.id, root, "docs")
        .await
        .expect("dir")
        .node
        .id;
    let login = app
        .post("/login")
        .form([("login", "root"), ("password", support::PASSWORD)])
        .await;
    login.assert_authenticated();

    app.post("/admin/users")
        .with_cookies_from(&login)
        .from("/admin/users")
        .json(json!({ "username": "bob", "password": support::PASSWORD }))
        .await
        .assert_redirect_back();
    app.post("/admin/groups")
        .with_cookies_from(&login)
        .from("/admin/groups")
        .json(json!({ "name": "staff" }))
        .await
        .assert_redirect_back();
    app.post(format!("/files/{folder}/shares"))
        .with_cookies_from(&login)
        .json(json!({ "grantee": { "kind": "link" }, "role": "viewer" }))
        .await
        .assert_status(201);

    expect_one(&app, "admin.user.create", admin.user.id, "bob").await;
    expect_one(&app, "admin.group.create", admin.user.id, "staff").await;
    expect_one(&app, "share.create", admin.user.id, "docs").await;
}

async fn expect_one(app: &Application, action: &str, actor: i64, label: &str) {
    let found = events(app, action).await;
    assert_eq!(found.len(), 1, "{action}");
    assert_eq!(found[0].actor_name, "root");
    assert_eq!(found[0].actor_id, Some(actor));
    assert_eq!(found[0].object_label, label);
}

#[laravel::test(app = support::app)]
async fn a_stateless_ocs_share_is_recorded_once_with_the_basic_login_as_actor(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &alice).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let root = cloud
        .files()
        .root(alice.user.id)
        .await
        .expect("root")
        .node
        .id;
    cloud
        .files()
        .create_dir(alice.user.id, root, "docs")
        .await
        .expect("dir");

    app.post("/ocs/v2.php/apps/files_sharing/api/v1/shares")
        .header("authorization", support::basic("alice", &secret))
        .header("ocs-apirequest", "true")
        .form([("path", "/docs"), ("shareType", "3")])
        .await
        .assert_ok();

    let found = events(&app, "share.create").await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actor_name, "alice");
    assert_eq!(found[0].object_label, "docs");
    let with = found[0].details.0.get("with").map(String::as_str);
    assert_eq!(with, Some("public link"));
}

#[laravel::test(app = support::app)]
async fn a_refused_basic_login_is_not_held_against_the_claimed_person(app: Application) {
    support::member(&app, "alice", false).await;

    app.post("/ocs/v2.php/apps/files_sharing/api/v1/shares")
        .header("authorization", support::basic("alice", "not-the-password"))
        .header("ocs-apirequest", "true")
        .form([("path", "/docs"), ("shareType", "3")])
        .await
        .assert_status(401);

    let found = events(&app, "share.create").await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actor_id, None);
    assert_eq!(found[0].actor_name, "unknown");
    assert_eq!(
        found[0].details.0.get("claimedLogin").map(String::as_str),
        Some("alice")
    );
}

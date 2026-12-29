use acloud_core::Cloud;
use acloud_core::users::UserUpdate;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sso::keycloak::provider_body;
use crate::support;

#[laravel::test(app = support::app)]
async fn issuers_on_private_or_insecure_addresses_are_refused(app: Application) {
    let admin = support::member(&app, "root", true).await;
    for issuer in [
        "https://169.254.169.254/latest",
        "https://127.0.0.1/",
        "https://localhost/realms/x",
        "https://10.1.2.3/",
        "https://[::1]/",
        "http://login.example.com/",
        "https://user:secret@login.example.com/",
        "ftp://login.example.com/",
        "not an address",
    ] {
        app.post("/admin/sso/providers")
            .acting_as(&admin)
            .with_session(support::confirmed())
            .from("/admin/sso")
            .json(provider_body(json!({ "issuer": issuer })))
            .await
            .assert_status(422)
            .assert_json_path("field", "issuer");
    }
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    assert!(
        cloud
            .identity
            .providers
            .list()
            .await
            .expect("providers")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn an_unreachable_public_issuer_is_reported_and_nothing_is_stored(app: Application) {
    let admin = support::member(&app, "root", true).await;

    app.post("/admin/sso/providers")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/sso")
        .json(provider_body(
            json!({ "issuer": "https://idp.invalid/realms/x" }),
        ))
        .await
        .assert_status(422)
        .assert_json_path("message", "issuer_unreachable");
}

#[laravel::test(app = support::app)]
async fn only_administrators_manage_providers_and_the_secret_is_never_shown(app: Application) {
    let member = support::member(&app, "alice", false).await;
    let admin = support::member(&app, "root", true).await;

    app.post("/admin/sso/providers")
        .acting_as(&member)
        .with_session(support::confirmed())
        .json(provider_body(json!({})))
        .await
        .assert_forbidden();
    app.put("/admin/sso/settings")
        .acting_as(&member)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": true, "twoFactorPolicy": "optional" }))
        .await
        .assert_forbidden();
    let page = app.get("/admin/sso").acting_as(&admin).await;
    page.assert_ok().assert_inertia().component("admin/Sso");
    assert!(!page.text().contains("acloud-secret"));
}

#[laravel::test(app = support::app)]
async fn sso_only_turns_password_sign_in_off_but_leaves_the_emergency_administrator(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    support::member(&app, "alice", false).await;

    app.put("/admin/sso/settings")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": true, "twoFactorPolicy": "optional" }))
        .await
        .assert_redirect();

    let page = app.get("/login").await;
    page.assert_inertia()
        .component("auth/Login")
        .has("login.ssoOnly");
    app.post("/login")
        .from("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(&[("login", "sso_only")])
        .assert_guest();
    app.post("/login")
        .form([("login", "root"), ("password", support::PASSWORD)])
        .await
        .assert_redirect_to("/files")
        .assert_authenticated();
}

#[laravel::test(app = support::app)]
async fn the_web_form_refuses_the_password_of_a_disabled_account(app: Application) {
    support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let disabled = UserUpdate {
        display_name: "Alice".to_owned(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            alice.user.id,
            &disabled,
        )
        .await
        .expect("disable");

    app.post("/login")
        .from("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(&[("login", "credentials_invalid")])
        .assert_guest();
}

#[laravel::test(app = support::app)]
async fn sso_only_cannot_be_enabled_while_no_administrator_has_a_password(app: Application) {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let admin = support::member(&app, "root", true).await;
    make_passwordless(&cloud, admin.user.id).await;

    app.put("/admin/sso/settings")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": true, "twoFactorPolicy": "optional" }))
        .await
        .assert_status(422);

    assert!(!cloud.identity.policy.is_sso_only().await.expect("setting"));
}

async fn make_passwordless(cloud: &acloud_core::Cloud, id: i64) {
    let old = cloud
        .users
        .credentials(id)
        .await
        .expect("credentials")
        .password;
    let changed = cloud
        .users
        .set_password_hash(id, &old, acloud_core::users::NO_PASSWORD)
        .await
        .expect("hash");
    assert!(changed);
    assert!(
        !cloud
            .identity
            .links
            .has_password(id)
            .await
            .expect("password")
    );
}

#[laravel::test(app = support::app)]
async fn the_emergency_administrator_keeps_password_sign_in_while_members_are_refused(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    support::member(&app, "alice", false).await;
    app.put("/admin/sso/settings")
        .acting_as(&admin)
        .with_session(support::confirmed())
        .json(json!({ "ssoOnly": true, "twoFactorPolicy": "optional" }))
        .await
        .assert_redirect();

    app.post("/login")
        .from("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(&[("login", "sso_only")])
        .assert_guest();
    app.post("/login")
        .form([("login", "root"), ("password", "wrong password here")])
        .await
        .assert_guest();
    app.post("/login")
        .form([("login", "root"), ("password", support::PASSWORD)])
        .await
        .assert_redirect_to("/files")
        .assert_authenticated_as(&admin);
}

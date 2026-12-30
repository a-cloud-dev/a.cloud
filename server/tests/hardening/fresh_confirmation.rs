use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

fn refused(response: &TestResponse, route: &str) {
    assert_eq!(response.status().as_u16(), 422, "{route}");
    assert_eq!(response.json()["code"], "confirmation_required", "{route}");
}

#[laravel::test(app = support::app)]
async fn what_hands_out_an_account_asks_the_administrator_again(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let bob = support::member(&app, "bob", false).await.user.id;
    let new = json!({"username": "eve", "displayName": "Eve", "password": support::PASSWORD, "isAdmin": true});
    let promoted = json!({"displayName": "bob", "isAdmin": true});
    let password = json!({"password": "another long password"});
    let settings = json!({"ssoOnly": false, "twoFactorPolicy": "optional"});

    for (route, request) in [
        ("create", app.post("/admin/users").json(new)),
        (
            "promote",
            app.put(format!("/admin/users/{bob}")).json(promoted),
        ),
        (
            "password",
            app.put(format!("/admin/users/{bob}/password"))
                .json(password),
        ),
        (
            "factor",
            app.delete(format!("/admin/users/{bob}/second-factor"))
                .json(json!({})),
        ),
        ("settings", app.put("/admin/sso/settings").json(settings)),
        (
            "provider",
            app.delete("/admin/sso/providers/1").json(json!({})),
        ),
    ] {
        refused(&request.acting_as(&admin).await, route);
    }
    let identity = app
        .delete("/account/identities/1")
        .acting_as(&admin)
        .json(json!({}))
        .await;
    refused(&identity, "identity");

    let cloud = app.resolve::<acloud_core::Cloud>().await;
    assert_eq!(cloud.users.count().await.expect("count"), 2);
    assert!(!cloud.users.find(bob).await.expect("bob").is_admin);
}

#[laravel::test(app = support::app)]
async fn a_fresh_confirmation_and_harmless_changes_pass(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let bob = support::member(&app, "bob", false).await.user.id;

    app.put(format!("/admin/users/{bob}"))
        .acting_as(&admin)
        .from("/admin/users")
        .json(json!({"displayName": "Bobby", "isAdmin": false}))
        .await
        .assert_redirect();
    app.put(format!("/admin/users/{bob}"))
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/users")
        .json(json!({"displayName": "Bobby", "isAdmin": true}))
        .await
        .assert_redirect();
}

#[laravel::test(app = support::app)]
async fn the_dialog_learns_which_ways_an_account_has(app: Application) {
    let account = support::member(&app, "alice", false).await;

    let asked = app
        .get("/account/security/confirm")
        .acting_as(&account)
        .await;

    let expected = json!({"password": true, "code": false, "passkey": false, "fresh": false});
    assert_eq!(asked.assert_ok().json(), expected);
}

#[laravel::test(app = support::app)]
async fn a_password_the_policy_refuses_confirms_nothing(app: Application) {
    let account = support::member(&app, "alice", false).await;
    support::member(&app, "root", true).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    cloud.identity.policy.set_sso_only(true).await.expect("sso");

    let asked = app
        .get("/account/security/confirm")
        .acting_as(&account)
        .await;
    assert_eq!(asked.assert_ok().json()["password"], false);
    app.post("/account/security/confirm")
        .json(json!({"currentPassword": support::PASSWORD}))
        .acting_as(&account)
        .await;

    let after = app
        .get("/account/security/confirm")
        .acting_as(&account)
        .await;
    assert_eq!(after.json()["fresh"], false);
}

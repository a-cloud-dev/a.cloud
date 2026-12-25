#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::Cloud;
use acloud_core::identity::NewLoginSession;
use acloud_core::users::NewUser;
use laravel::testing::prelude::*;
use serde_json::json;

async fn session_for(cloud: &Cloud, user: i64) {
    cloud
        .identity
        .sessions
        .create(NewLoginSession {
            user_id: user,
            method: "password".to_owned(),
            ip: "203.0.113.1".to_owned(),
            user_agent: "test".to_owned(),
            sso: None,
        })
        .await
        .expect("session");
}

fn candidate(name: &str, password: &str) -> NewUser {
    NewUser {
        username: name.to_owned(),
        display_name: name.to_owned(),
        email: None,
        password: password.to_owned(),
        is_admin: false,
        quota_bytes: None,
    }
}

#[laravel::test(app = support::app)]
async fn only_administrators_change_the_security_settings(app: Application) {
    let member = support::member(&app, "mia", false).await;
    support::member(&app, "root", true).await;

    app.put("/admin/security/password-policy")
        .acting_as(&member)
        .json(json!({"minLength": 14}))
        .await
        .assert_forbidden();
    app.delete("/admin/security/sessions")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.delete(format!("/admin/security/users/{}/tokens", member.user.id))
        .acting_as(&member)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn the_password_policy_changes_what_a_new_password_needs_and_is_audited(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;

    app.put("/admin/security/password-policy")
        .acting_as(&admin)
        .json(json!({"minLength": 3}))
        .await
        .assert_status(422);
    app.put("/admin/security/password-policy")
        .acting_as(&admin)
        .json(json!({"minLength": 14}))
        .await
        .assert_redirect();

    assert!(
        cloud
            .users
            .create(candidate("short", "twelve-chars"))
            .await
            .is_err()
    );
    assert!(
        cloud
            .users
            .create(candidate("long", "fourteen-chars"))
            .await
            .is_ok()
    );
    let found = cloud
        .identity
        .audit
        .search(
            &acloud_core::identity::AuditFilter {
                action: Some("admin.password_policy.update".to_owned()),
                ..Default::default()
            },
            5,
        )
        .await
        .expect("audit");
    assert_eq!(
        found.iter().filter(|event| event.outcome == "ok").count(),
        1
    );

    app.put("/admin/security/password-policy")
        .acting_as(&admin)
        .json(json!({"minLength": 10}))
        .await
        .assert_redirect();
}

#[laravel::test(app = support::app)]
async fn ending_every_session_keeps_mine(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let other = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    session_for(&cloud, admin.user.id).await;
    session_for(&cloud, other.user.id).await;
    session_for(&cloud, other.user.id).await;

    app.delete("/admin/security/sessions")
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(
        cloud
            .identity
            .sessions
            .list(other.user.id)
            .await
            .expect("list")
            .len(),
        0
    );
    assert!(
        !cloud
            .identity
            .sessions
            .list(admin.user.id)
            .await
            .expect("list")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn the_overview_counts_sessions_and_revoking_tokens_empties_a_person(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let other = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    session_for(&cloud, admin.user.id).await;
    session_for(&cloud, other.user.id).await;
    session_for(&cloud, other.user.id).await;
    cloud
        .tokens
        .issue(other.user.id, "phone")
        .await
        .expect("token");

    app.get("/admin/sso")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("security.totalSessions", |total: i64| total >= 3)
        .equals("security.tokenUsers.0.appPasswords", 1);

    app.delete(format!("/admin/security/users/{}/tokens", other.user.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(
        cloud
            .tokens
            .list(other.user.id)
            .await
            .expect("tokens")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn a_refused_sign_in_provider_keeps_its_secret_out_of_the_session(app: Application) {
    let admin = support::member(&app, "root", true).await;

    app.post("/admin/sso/providers")
        .acting_as(&admin)
        .from("/admin/sso")
        .json(json!({"slug": "", "label": "Company", "issuer": "https://login.example.org", "clientId": "cloud", "clientSecret": "example-client-secret"}))
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_with_errors(&["slug"])
        .assert_session_has_input("label", "Company")
        .assert_session_missing_input("clientSecret");
}

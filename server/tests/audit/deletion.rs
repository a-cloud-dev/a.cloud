use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::audit::events::events;
use crate::audit::sessions::{alive, sign_in};
use crate::support;

async fn signed_in_admin(app: &Application) -> TestResponse {
    app.post("/login")
        .form([("login", "root"), ("password", support::PASSWORD)])
        .await
}

async fn issued_token(app: &Application, user: i64) -> String {
    let cloud = app.resolve::<Cloud>().await;
    let (_, secret) = cloud.tokens.issue(user, "phone").await.expect("token");

    secret
}

async fn token_works(app: &Application, secret: &str) -> bool {
    let cloud = app.resolve::<Cloud>().await;

    cloud
        .tokens
        .authenticate("alice", secret, "203.0.113.5")
        .await
        .is_ok()
}

async fn gone_and_audited(app: &Application, session: &TestResponse, secret: &str, id: i64) {
    assert!(!alive(app, session).await);
    assert!(!token_works(app, secret).await);
    let found = events(app, "admin.user.delete").await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actor_name, "root");
    assert_eq!(found[0].object_id, id.to_string());
}

#[laravel::test(app = support::app)]
async fn keeping_a_deleted_account_ends_its_sessions_and_tokens_and_is_audited(app: Application) {
    support::member(&app, "root", true).await;
    let admin = signed_in_admin(&app).await;
    let account = support::member(&app, "alice", false).await;
    let session = sign_in(&app, "Firefox").await;
    let secret = issued_token(&app, account.user.id).await;
    assert!(alive(&app, &session).await && token_works(&app, &secret).await);

    app.delete(format!("/admin/users/{}", account.user.id))
        .with_cookies_from(&admin)
        .from("/admin/users")
        .json(json!({"mode": "keep", "targetId": null}))
        .await
        .assert_redirect_back();

    gone_and_audited(&app, &session, &secret, account.user.id).await;
}

#[laravel::test(app = support::app)]
async fn transferring_an_account_ends_its_sessions_and_tokens_and_is_audited(app: Application) {
    support::member(&app, "root", true).await;
    let admin = signed_in_admin(&app).await;
    let heir = support::member(&app, "heir", false).await;
    let account = support::member(&app, "alice", false).await;
    let session = sign_in(&app, "Firefox").await;
    let secret = issued_token(&app, account.user.id).await;

    app.delete(format!("/admin/users/{}", account.user.id))
        .with_cookies_from(&admin)
        .from("/admin/users")
        .json(json!({"mode": "user", "targetId": heir.user.id}))
        .await
        .assert_redirect_back();

    gone_and_audited(&app, &session, &secret, account.user.id).await;
}

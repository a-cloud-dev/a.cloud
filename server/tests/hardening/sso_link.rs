use acloud_core::Cloud;
use acloud_core::identity::{SsoClaims, Step};
use app::identity::login::PendingLink;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::second_factor::helpers::password_login;
use crate::support;

async fn pend(app: &Application, visit: &TestResponse, user_id: i64) {
    let claims = SsoClaims {
        issuer: "https://issuer.example".to_owned(),
        subject: "subject-1".to_owned(),
        email: Some("alice@example.org".to_owned()),
        email_verified: true,
        ..SsoClaims::default()
    };

    let link = PendingLink {
        provider_id: 1,
        claims,
        user_id,
    };
    let steps = app.resolve::<Cloud>().await.identity.steps.clone();
    let session = support::session_of(visit);
    let begun = steps.begin(Step::ProviderLink, &session, Some(user_id), &link);
    begun.await.expect("a begun link");
}

#[laravel::test(app = support::app)]
async fn an_open_browser_alone_links_no_provider(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let session = password_login(&app, "alice").await;
    pend(&app, &session, alice.user.id).await;

    app.post("/account/sso/confirm")
        .from("/account/sso/confirm")
        .with_cookies_from(&session)
        .with_session(json!({"identity": {"confirmed": 0}}))
        .await
        .assert_redirect_back_with_errors(&["confirmation"]);
    app.post("/account/sso/keycloak/link")
        .acting_as(&alice)
        .from("/account/security")
        .await
        .assert_redirect_back_with_errors(&["confirmation"]);

    let cloud = app.resolve::<Cloud>().await;
    let links = cloud.identity.links.list(alice.user.id).await;
    assert!(links.expect("links").is_empty());
}

#[laravel::test(app = support::app)]
async fn a_pending_link_cannot_be_confirmed_by_somebody_else(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;

    let session = password_login(&app, "bob").await;
    pend(&app, &session, alice.user.id).await;
    app.post("/account/sso/confirm")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/account/security");
    pend(&app, &session, alice.user.id).await;
    app.get("/account/sso/confirm")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/account/security");

    assert!(
        cloud
            .identity
            .links
            .list(bob.user.id)
            .await
            .expect("links")
            .is_empty()
    );
    assert!(
        cloud
            .identity
            .links
            .list(alice.user.id)
            .await
            .expect("links")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn signing_in_as_somebody_else_drops_a_pending_link(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;

    let visit = app.get("/login").await;
    pend(&app, &visit, alice.user.id).await;
    let bob_in = app
        .post("/login")
        .with_cookies_from(&visit)
        .form([("login", "bob"), ("password", support::PASSWORD)])
        .await;
    bob_in.assert_authenticated();

    app.get("/account/sso/confirm")
        .with_cookies_from(&bob_in)
        .await
        .assert_redirect_to("/account/security");
    let steps = app.resolve::<Cloud>().await.identity.steps.clone();
    let session = support::session_of(&bob_in);
    let left = steps.read::<PendingLink>(Step::ProviderLink, &session);
    assert!(left.await.expect("steps").is_none());
}

#[laravel::test(app = support::app)]
async fn a_pending_link_is_still_there_after_its_person_signed_in(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let visit = app.get("/login").await;
    pend(&app, &visit, alice.user.id).await;

    app.post("/login")
        .with_cookies_from(&visit)
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_redirect_to("/account/sso/confirm");
}

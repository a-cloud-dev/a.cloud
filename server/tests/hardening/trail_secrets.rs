use acloud_base::audit;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

use crate::second_factor::helpers::stored_provider;
use crate::support;

async fn trail(cloud: &Cloud) -> String {
    let mut connection = cloud.base.connection().await.expect("connection");
    let everything = audit::Filter::default();
    let csv = audit::export(&mut connection, &everything).await;
    String::from_utf8(csv.expect("trail")).expect("text")
}

#[laravel::test(app = support::app)]
async fn the_token_of_a_login_of_a_client_never_reaches_the_trail(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let flow = cloud.tokens.start_flow("A phone", "192.0.2.1").await;
    let token = flow.expect("flow").login_token;
    let path = format!("/login/flow/{token}");

    app.post(&path)
        .acting_as(&account)
        .json(serde_json::json!({}))
        .await
        .assert_status(422);
    app.post(&path)
        .acting_as(&account)
        .with_session(support::confirmed())
        .await
        .assert_redirect();

    let written = trail(&cloud).await;
    assert!(!written.contains(&token), "{written}");
    assert_eq!(written.matches("app_password.grant").count(), 2);
    assert_eq!(written.matches("A phone").count(), 2, "{written}");
}

#[laravel::test(app = support::app)]
async fn an_answer_nobody_asked_a_provider_for_is_recorded_a_limited_number_of_times(
    app: Application,
) {
    let _clock = app.freeze_time();
    let cloud = app.resolve::<Cloud>().await;
    stored_provider(&cloud, "https://issuer.example").await;
    let mut last = None;
    for _ in 0..80 {
        last = Some(app.get("/auth/sso/there/callback?error=x").await);
    }

    last.expect("an answer").assert_status(429);
    let written = trail(&cloud).await.matches("auth.login").count();
    assert!((1..=60).contains(&written), "{written}");
}

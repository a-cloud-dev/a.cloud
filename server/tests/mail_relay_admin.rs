use crate::support;
use acloud_core::Cloud;
use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::json;

const SECRET: &str = "smtp-secret-value";

#[laravel::test(app = support::app)]
async fn only_administrators_change_the_relay(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    app.put("/admin/mail/relay")
        .acting_as(&alice)
        .json(json!({"host": "relay.example.org", "port": 587, "username": "", "password": null}))
        .await
        .assert_forbidden();
    app.post("/admin/mail/relay/test")
        .acting_as(&alice)
        .json(json!({"to": null}))
        .await
        .assert_forbidden();
    app.delete("/admin/mail/relay")
        .acting_as(&alice)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn the_password_is_stored_sealed_and_never_shown(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let saved = app
        .put("/admin/mail/relay")
        .acting_as(&admin)
        .json(json!({"host": "Email-SMTP.eu-central-1.amazonaws.com.", "port": 587, "username": "AKIAEXAMPLE", "password": SECRET}))
        .await;
    saved.assert_ok();
    assert_eq!(
        saved.json()["host"],
        "email-smtp.eu-central-1.amazonaws.com"
    );
    assert_eq!(saved.json()["hasPassword"], true);
    assert!(!saved.text().contains(SECRET));
    let cloud = app.resolve::<Cloud>().await;
    let raw = cloud
        .settings
        .get("mail.relay")
        .await
        .expect("read")
        .expect("stored");
    assert!(!raw.contains(SECRET), "{raw}");
    let page = app.get("/admin/mail").acting_as(&admin).await;
    page.assert_ok();
    assert!(!page.text().contains(SECRET));
    let kept = app
        .put("/admin/mail/relay")
        .acting_as(&admin)
        .json(json!({"host": "email-smtp.eu-central-1.amazonaws.com", "port": 465, "username": "AKIAEXAMPLE", "password": null}))
        .await;
    kept.assert_ok();
    assert_eq!(kept.json()["hasPassword"], true);
    assert_eq!(kept.json()["port"], 465);
}

#[laravel::test(app = support::app)]
async fn a_new_username_needs_its_password_and_an_empty_one_drops_the_login(app: Application) {
    let admin = support::member(&app, "root", true).await;
    app.put("/admin/mail/relay")
        .acting_as(&admin)
        .json(json!({"host": "smtp-relay.brevo.com", "port": 587, "username": "first", "password": SECRET}))
        .await
        .assert_ok();
    app.put("/admin/mail/relay")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({"host": "smtp-relay.brevo.com", "port": 587, "username": "second", "password": null}))
        .await
        .assert_status(422);
    let open = app
        .put("/admin/mail/relay")
        .acting_as(&admin)
        .json(json!({"host": "relay.uni.example", "port": 25, "username": "", "password": null}))
        .await;
    open.assert_ok();
    assert_eq!(open.json()["hasPassword"], false);
    app.put("/admin/mail/relay")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({"host": "not a host", "port": 587, "username": "", "password": null}))
        .await
        .assert_status(422);
}

#[laravel::test(app = support::app)]
async fn the_test_reports_an_unreachable_relay_and_removing_it_returns_to_direct_delivery(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    app.post("/admin/mail/relay/test")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(json!({"to": null}))
        .await
        .assert_status(422);
    app.put("/admin/mail/relay")
        .acting_as(&admin)
        .json(json!({"host": "localhost", "port": 1, "username": "", "password": null}))
        .await
        .assert_ok();
    let tested = app
        .post("/admin/mail/relay/test")
        .acting_as(&admin)
        .json(json!({"to": "someone@example.org"}))
        .await;
    tested.assert_ok();
    assert_eq!(tested.json()["ok"], false);
    assert_eq!(tested.json()["queued"], false);
    assert!(
        !tested.json()["message"]
            .as_str()
            .expect("message")
            .is_empty()
    );
    app.delete("/admin/mail/relay")
        .acting_as(&admin)
        .await
        .assert_status(204);
    let cloud = app.resolve::<Cloud>().await;
    assert!(cloud.mail.relay_settings().await.expect("read").is_none());
}

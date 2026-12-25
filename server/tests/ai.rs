#![expect(dead_code)]

mod support;

use acloud_core::Cloud;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn unreadable_settings_close_everything(app: &Application, admin: &Account) {
    let cloud = app.resolve::<Cloud>().await;
    let broken = cloud.settings.set("ai.settings", "not json").await;
    assert!(broken.is_ok(), "{broken:?}");
    app.get("/admin/ai")
        .acting_as(admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("settings.enabled", false)
        .equals("settings.allowExternalMcp", false)
        .equals("settings.disabledApps", json!(["files"]));
}

fn ai_form(model: &str) -> Value {
    json!({
        "enabled": true,
        "provider": "ollama_cloud",
        "endpoint": "https://ollama.com",
        "model": model,
        "apiKey": "secret-ollama-token",
        "clearApiKey": false,
        "confirmation": "write_only",
        "disabledApps": ["files"],
        "allowExternalMcp": true,
    })
}

async fn a_refused_ai_form_names_the_field_and_keeps_the_key_out_of_the_session(
    app: &Application,
    admin: &Account,
) {
    app.put("/admin/ai")
        .acting_as(admin)
        .from("/admin/ai")
        .json(ai_form("not a model"))
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_with_errors(&["model"])
        .assert_session_has_input("model", "not a model")
        .assert_session_missing_input("apiKey");
}

async fn the_connection_test_tells_its_result_on_the_page_once(app: &Application, admin: &Account) {
    let probe = app
        .post("/admin/ai/test")
        .acting_as(admin)
        .from("/admin/ai")
        .json(json!({}))
        .header("accept", support::VISIT)
        .await;
    probe.assert_redirect_back();
    let page = app
        .get("/admin/ai")
        .acting_as(admin)
        .with_cookies_from(&probe)
        .await;
    page.assert_inertia().has_flash("aiTest.message");
    app.get("/admin/ai")
        .acting_as(admin)
        .with_cookies_from(&page)
        .await
        .assert_inertia()
        .missing_flash("aiTest");
}

#[laravel::test(app = support::app)]
async fn ai_is_off_by_default_and_admin_can_configure_provider_and_restrictions(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "alice", false).await;

    unreadable_settings_close_everything(&app, &admin).await;
    a_refused_ai_form_names_the_field_and_keeps_the_key_out_of_the_session(&app, &admin).await;
    the_connection_test_tells_its_result_on_the_page_once(&app, &admin).await;

    let initial: acloud_api::AiPublicStatus = serde_json::from_value(
        app.get("/ai/status")
            .acting_as(&member)
            .await
            .assert_ok()
            .json(),
    )
    .expect("ai status");
    assert!(!initial.enabled);

    app.get("/admin/ai")
        .acting_as(&member)
        .await
        .assert_forbidden();

    app.get("/admin/ai")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Ai");

    app.put("/admin/ai")
        .acting_as(&admin)
        .from("/admin/ai")
        .json(ai_form("qwen2.5:14b"))
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_without_errors();
    app.get("/admin/ai")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("settings.enabled", true)
        .equals("settings.hasApiKey", true)
        .equals("settings.disabledApps", json!(["files"]));

    let updated: acloud_api::AiPublicStatus = serde_json::from_value(
        app.get("/ai/status")
            .acting_as(&member)
            .await
            .assert_ok()
            .json(),
    )
    .expect("updated ai status");
    assert!(updated.enabled);
    assert_eq!(updated.disabled_apps, vec!["files".to_owned()]);
}

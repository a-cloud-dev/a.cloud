#![expect(dead_code)]

mod support;

use acloud_core::Cloud;
use acloud_core::testing::settings::store;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn unreadable_settings_close_everything(app: &Application, admin: &Account) {
    let cloud = app.resolve::<Cloud>().await;
    let broken = store(&cloud.base, "ai.settings", "not json").await;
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
        .with_session(crate::support::confirmed())
        .from("/admin/ai")
        .json(ai_form("not a model"))
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_with_errors(&["model"])
        .assert_session_missing_input("apiKey");
}

async fn the_connection_test_tells_its_result_on_the_page_once(app: &Application, admin: &Account) {
    let probe = app
        .post("/admin/ai/test")
        .acting_as(admin)
        .with_session(crate::support::confirmed())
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
    page.assert_inertia().has_flash("aiTest.fault");
    app.get("/admin/ai")
        .acting_as(admin)
        .with_cookies_from(&page)
        .await
        .assert_inertia()
        .missing_flash("aiTest");
}

#[laravel::test(app = support::app)]
async fn a_saved_key_does_not_follow_to_another_endpoint(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let save = async |form: Value| {
        app.put("/admin/ai")
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .json(form)
            .header("accept", support::VISIT)
            .await;
        app.get("/admin/ai").acting_as(&admin).await
    };
    save(ai_form("llama3")).await;

    let mut same = ai_form("llama3.1");
    same["apiKey"] = Value::Null;
    let kept = save(same.clone()).await;
    let mut moved = same;
    moved["endpoint"] = json!("https://elsewhere.example.org");
    let dropped = save(moved).await;

    kept.assert_inertia().equals("settings.hasApiKey", true);
    dropped.assert_inertia().equals("settings.hasApiKey", false);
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
        .with_session(crate::support::confirmed())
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

async fn assert_enabled(app: &Application, member: &Account, enabled: bool) {
    app.get("/ai/status")
        .acting_as(member)
        .await
        .assert_ok()
        .assert_json_path("enabled", json!(enabled));
}

#[laravel::test(app = support::app)]
async fn a_node_sees_at_once_that_another_node_switched_ai_off(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let member = support::member(&app, "alice", false).await;
    let data = tempfile::tempdir().expect("tempdir");
    let other = Cloud::with_pool(cloud.db.clone(), data.path()).expect("second node");
    let enabled = json!({
        "enabled": true,
        "provider": "ollama_cloud",
        "endpoint": "https://ollama.com",
        "model": "m",
        "sealedApiKey": null,
        "confirmation": "write_only",
        "disabledApps": [],
        "allowExternalMcp": false,
        "maxSteps": 6,
    })
    .to_string();

    let switched_on = store(&other.base, "ai.settings", &enabled).await;
    assert!(switched_on.is_ok(), "{switched_on:?}");
    assert_enabled(&app, &member, true).await;
    let switched_off = store(&other.base, "ai.settings", "not json").await;
    assert!(switched_off.is_ok(), "{switched_off:?}");
    assert_enabled(&app, &member, false).await;
}

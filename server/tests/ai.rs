#![expect(dead_code)]

mod support;

use acloud_core::Cloud;
use acloud_core::testing::settings::store;
use app::support::Account;
use laravel::testing::prelude::*;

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

#[laravel::test(app = support::app)]
async fn ai_is_off_by_default_and_admin_can_configure_provider_and_restrictions(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "alice", false).await;

    unreadable_settings_close_everything(&app, &admin).await;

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

    let saved: acloud_api::AiSettingsView = serde_json::from_value(
        app.put("/admin/ai")
            .acting_as(&admin)
            .json(json!({
                "enabled": true,
                "provider": "ollama_cloud",
                "endpoint": "https://ollama.com",
                "model": "qwen2.5:14b",
                "apiKey": "secret-ollama-token",
                "clearApiKey": false,
                "confirmation": "write_only",
                "disabledApps": ["files"],
                "allowExternalMcp": true,
            }))
            .await
            .assert_ok()
            .json(),
    )
    .expect("saved ai settings");
    assert!(saved.enabled);
    assert!(saved.has_api_key);
    assert_eq!(saved.disabled_apps, vec!["files".to_owned()]);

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

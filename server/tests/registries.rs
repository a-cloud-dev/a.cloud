use crate::support;
use acloud_core::Cloud;
use acloud_core::plugins;
use laravel::testing::prelude::*;

fn plugin_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

#[laravel::test(app = plugin_app)]
async fn a_registry_that_cannot_be_read_is_added_and_says_why(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let added = app
        .post("/admin/store/registries")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({
            "name": "Gone",
            "url": "http://127.0.0.1:1/index.json",
            "publicKeyEd25519": "a".repeat(64),
        }))
        .await;
    added.assert_redirect();
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let kept = plugins::registries::list(&mut *cloud.connection().await.expect("list"))
        .await
        .expect("list");
    let gone = kept.iter().find(|registry| registry.id == "gone");
    assert!(gone.is_some_and(|registry| !registry.sync_error.is_empty()));
}

#[laravel::test(app = plugin_app)]
async fn a_registry_without_a_key_is_not_added(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    for key in ["", "abc"] {
        let added = app
            .post("/admin/store/registries")
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(json!({
                "name": "Open",
                "url": "http://127.0.0.1:1/index.json",
                "publicKeyEd25519": key,
            }))
            .await;
        assert_eq!(added.status(), 422, "{}", added.text());
    }
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let kept = plugins::registries::list(&mut *cloud.connection().await.expect("list"))
        .await
        .expect("list");
    assert!(!kept.iter().any(|registry| registry.id == "open"));
}

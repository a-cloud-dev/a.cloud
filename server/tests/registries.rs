use crate::support;
use acloud_core::Cloud;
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
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .json(json!({
            "name": "Gone",
            "url": "http://127.0.0.1:1/index.json",
            "publicKeyEd25519": "a".repeat(64),
        }))
        .await;
    added.assert_redirect();
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let kept = acloud_apps::registries::list(&mut cloud.connection().await.expect("list"))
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
            .with_session(crate::support::confirmed())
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
    let kept = acloud_apps::registries::list(&mut cloud.connection().await.expect("list"))
        .await
        .expect("list");
    assert!(!kept.iter().any(|registry| registry.id == "open"));
}

#[laravel::test(app = plugin_app)]
async fn a_name_that_belongs_to_a_source_already_is_refused_and_changes_nothing(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let add = async |name: &str, url: &str, key: &str| {
        app.post("/admin/store/registries")
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(json!({
                "name": name,
                "url": url,
                "publicKeyEd25519": key.repeat(64),
            }))
            .await
    };
    add("My shop", "http://127.0.0.1:1/index.json", "a")
        .await
        .assert_redirect();

    let refused = add("my-SHOP", "http://127.0.0.1:2/index.json", "b").await;

    assert_eq!(refused.status(), 422, "{}", refused.text());
    let refused: serde_json::Value = serde_json::from_str(&refused.text()).expect("a reason");
    assert_eq!(
        (&refused["field"], &refused["code"]),
        (&json!("name"), &json!("already_exists"))
    );
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let kept = acloud_apps::registries::list(&mut cloud.connection().await.expect("list"))
        .await
        .expect("list");
    let shop = kept.iter().find(|registry| registry.id == "my-shop");
    let shop = shop.expect("the first source");
    assert_eq!(shop.name, "My shop");
    assert_eq!(shop.url, "http://127.0.0.1:1/index.json");
    assert_eq!(shop.public_key_ed25519, "a".repeat(64));
}

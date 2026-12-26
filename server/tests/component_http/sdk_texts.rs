use acloud_core::Cloud;
use acloud_core::plugins;
use serde_json::json;

use super::world::World;

const PLUGIN: &str = "herald";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the plugin herald, built with the SDK"]
async fn a_plugin_built_with_the_sdk_installs_with_every_text_it_shows() {
    let path = std::env::var("ACLOUD_SDK_HERALD").expect("ACLOUD_SDK_HERALD");
    let package = std::fs::read(path).expect("the built package");
    let world = World::new().await;

    let (status, body) = world.submit(PLUGIN, "0.1.0", &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let enabled = json!({ "enabled": true });
    let (status, body) = world.admin_send("PUT", &desired, enabled).await;
    assert_eq!(status, 302, "{body}");
    let digest = acloud_plugins::sha256_hex(&package);
    let artifacts = json!([{ "plugin": PLUGIN, "digest": digest }]);
    let wanted = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    let path = "/admin/plugins/components/activate";
    let (status, body) = world.admin_send("POST", path, wanted).await;
    assert_eq!(status, 302, "{body}");

    let cloud = world.app.resolve::<Cloud>().await;
    let held = plugins::installed_app(&mut *cloud.connection().await.expect("the plugins"), PLUGIN)
        .await
        .expect("the plugins");
    let shown = held.expect("the plugin").manifest_json.to_string();
    for text in [
        "News was told.",
        "Eine Nachricht wurde erzählt.",
        "Unterschreibt die Ausweise von Lesern",
        "Druckt die Nachrichten",
        "Von Nachrichten erfahren",
        "{title} wurde erzählt",
        "Nachrichten für Programme",
        "Zählt die Nachrichten.",
    ] {
        assert!(shown.contains(text), "{text}: {shown}");
    }
}

#![expect(dead_code, clippy::expect_used)]

mod support;
#[path = "support/trust.rs"]
mod trust;

use std::path::{Path, PathBuf};

use acloud_core::Cloud;
use acloud_plugins::sdk::{generate_keypair_hex, pack_plugin_dir, parse_signing_key};
use laravel::testing::prelude::*;
use serde_json::json;

fn test_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn plugin_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/lighthouse")
        .join(name)
}

fn without_removed_modes(name: &str) -> tempfile::TempDir {
    let staged = tempfile::tempdir().expect("staging directory");
    copy_tree(&plugin_dir(name), staged.path());
    let manifest = staged.path().join("plugin.toml");
    let declared = std::fs::read_to_string(&manifest).expect("read manifest");
    let current = declared.replace("mode = \"remote-ui\"", "mode = \"declarative\"");
    std::fs::write(manifest, current).expect("write manifest");
    staged
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("read fixture") {
        let entry = entry.expect("fixture entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            std::fs::create_dir(&target).expect("create directory");
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy fixture file");
        }
    }
}

async fn upload_signed_lighthouse(app: &Application, admin: &app::support::Account, name: &str) {
    let (priv_hex, pub_hex) = generate_keypair_hex().expect("generate signing key");
    let key = parse_signing_key(&priv_hex).expect("signing key");
    let staged = without_removed_modes(name);
    let built = pack_plugin_dir(staged.path(), Some(&key)).expect("pack plugin");
    let sig_hex = built.signature.expect("signature");
    trust::trust_plugin_key(app, &pub_hex).await;

    app.post("/admin/store/upload")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-signature", &sig_hex)
        .header("accept", "application/json")
        .body(built.bytes)
        .await
        .assert_ok();
}

#[laravel::test(app = test_app)]
async fn paperless_and_github_lighthouse_plugins_pack_install_and_enforce_vpn_zone(
    app: Application,
) {
    let admin = support::member(&app, "admin", true).await;
    upload_signed_lighthouse(&app, &admin, "paperless-ngx").await;
    upload_signed_lighthouse(&app, &admin, "github-projects").await;

    let paperless_pub = app
        .post("/plugins/paperless-ngx/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(json!({"action": "tool:find_invoice", "payload": {"query": "ACME"}}))
        .await;
    paperless_pub.assert_forbidden();

    let paperless_vpn = app
        .post("/plugins/paperless-ngx/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "vpn")
        .json(json!({"action": "tool:find_invoice", "payload": {"query": "ACME"}}))
        .await
        .assert_ok()
        .json();
    assert_eq!(paperless_vpn["data"]["blocks"][0]["kind"], "visual");

    let hook = app
        .post("/plugins/github-projects/webhooks/github")
        .header("x-acloud-zone", "vpn")
        .json(json!({"action": "opened", "pull_request": {"number": 142}}))
        .await
        .assert_ok()
        .json();
    assert_eq!(hook["data"]["blocks"][0]["entityKind"], "pull_request");
}

#[laravel::test(app = test_app)]
async fn forms_lighthouse_plugin_accepts_public_submissions_via_one_way_diode_outbox(
    app: Application,
) {
    let admin = support::member(&app, "admin", true).await;
    upload_signed_lighthouse(&app, &admin, "forms").await;

    let canvas = app.get("/plugin-assets/forms/1.0.0/assets/form.html").await;
    canvas.assert_ok();
    assert!(
        canvas
            .header("content-security-policy")
            .unwrap_or("")
            .contains("sandbox allow-scripts")
    );

    let submitted = app
        .post("/p/forms/team-feedback")
        .header("x-acloud-zone", "public")
        .json(json!({"name": "Alice", "note": "Great workspace!"}))
        .await
        .assert_ok()
        .json();
    assert_eq!(submitted["data"]["blocks"][0]["visualKind"], "chart");

    let cloud = app.resolve::<Cloud>().await;
    let outbox = cloud.plugins.claim_outbox("vpn", 10).await.expect("outbox");
    assert_eq!(outbox.len(), 1);
    assert_eq!(outbox[0].plugin_id, "forms");
    assert_eq!(outbox[0].target_zone, "vpn");
    assert_eq!(outbox[0].event_type, "public:team-feedback");
}

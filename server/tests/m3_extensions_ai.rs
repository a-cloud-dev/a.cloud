#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::Cloud;
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_core::iam::By;
use acloud_core::testing::settings::store;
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

async fn save_policy(cloud: &Cloud, policy: ExposurePolicy) {
    let snapshot = cloud.access.snapshot().await.expect("snapshot");
    let mut policies: Vec<ExposurePolicy> = snapshot.policies.values().cloned().collect();
    policies.retain(|p| !(p.target_kind == policy.target_kind && p.target_id == policy.target_id));
    policies.push(policy);
    cloud
        .access
        .save_policies(&By::System("test"), &policies)
        .await
        .expect("policies");
}

#[laravel::test(app = test_app)]
async fn ai_block_export_creates_real_drive_csv_and_respects_zone_policy(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let cloud = app.resolve::<Cloud>().await;
    store(
        &cloud.base,
        "ai.settings",
        &json!({
            "enabled": true,
            "provider": "ollama",
            "endpoint": "http://127.0.0.1:11434",
            "model": "qwen2.5",
            "confirmation": "write_only",
            "disabledApps": [],
            "allowExternalMcp": false,
            "maxSteps": 4
        })
        .to_string(),
    )
    .await
    .expect("enable ai");

    let payload = json!({
        "action": "export_drive_csv",
        "blockKind": "visual",
        "payload": {
            "title": "Q4 Umsatz",
            "columns": ["Monat", "Umsatz"],
            "rows": [["Okt", "12000"], ["Nov", "15400"]]
        }
    });
    let body = app
        .post("/ai/block/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "vpn")
        .json(payload.clone())
        .await
        .assert_ok()
        .json();
    assert_eq!(body["ok"], true);
    assert!(body["data"]["fileId"].as_i64().unwrap_or(0) > 0);
    assert_eq!(body["data"]["name"], "Q4 Umsatz.csv");

    save_policy(
        &cloud,
        ExposurePolicy {
            target_kind: TargetKind::App,
            target_id: "files".to_owned(),
            min_zone_id: "vpn".to_owned(),
            outside_ui: OutsideUi::Lock,
            mask_metadata: false,
            allow_cross_zone_write_only: false,
        },
    )
    .await;

    app.post("/ai/block/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(payload)
        .await
        .assert_status(400);
}

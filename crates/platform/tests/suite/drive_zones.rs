#![expect(clippy::unwrap_used)]

use acloud_core::iam::By;
use std::time::Duration;

use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_runtime::Zone;

use crate::drive::{MAIN, give, own_file};
use crate::harness::{Env, NOTES};

async fn get_from(env: &Env, zone: &str, node: i64) -> String {
    let id = node.to_string();
    let step: &[&str] = &["file-get", &id];
    let mut call = env.invocation(NOTES, env.ada, MAIN, &[step]);
    call.caller.zone = Zone::new(zone);
    env.call(call, Duration::from_secs(10))
        .await
        .unwrap()
        .remove(0)
}

pub(crate) async fn close_files_outside_the_vpn(env: &Env) {
    env.cloud
        .access
        .save_policies(
            &By::System("test"),
            &[ExposurePolicy {
                target_kind: TargetKind::App,
                target_id: "files".to_owned(),
                min_zone_id: "vpn".to_owned(),
                outside_ui: OutsideUi::Lock,
                mask_metadata: false,
                allow_cross_zone_write_only: false,
            }],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_reads_files_through_an_app_only_where_files_may_be_opened() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "notes.txt").await;
    give(&env, env.ada, node, false).await.unwrap();
    close_files_outside_the_vpn(&env).await;

    let outside = get_from(&env, "public", node).await;
    let inside = get_from(&env, "vpn", node).await;

    assert_eq!(outside, "err:denied:");
    assert!(inside.starts_with("ok:file:"), "{inside}");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_closed_between_two_calls_stay_closed_for_the_second() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "notes.txt").await;
    give(&env, env.ada, node, false).await.unwrap();
    let before = get_from(&env, "public", node).await;

    close_files_outside_the_vpn(&env).await;
    let after = get_from(&env, "public", node).await;

    assert!(before.starts_with("ok:file:"), "{before}");
    assert_eq!(after, "err:denied:");
}

use acloud_apps::ComponentGrant;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::plugin_sql as stmt;
use acloud_rights::{Error as CapabilityError, require};

use crate::harness::{Env, INTERFACES, NOTES, OTHER, SCOPE};
use crate::lists::acting;

async fn revoke(env: &Env, interface: &str) {
    let capability = format!("acloud:platform/{interface}");
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: &capability,
        resource: None,
    };
    committed(&env.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Revoke(grant),
            &By::System("test"),
        )
        .await
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn log_transactions_and_peers_need_no_grant() {
    let env = Env::migrated().await;
    for interface in INTERFACES {
        revoke(&env, interface).await;
    }

    let lines = env
        .notes(&[
            &["begin"],
            &["x", stmt::ADD_NOTE, "t:refused"],
            &["rollback"],
            &["log", "still here"],
            &["installed", OTHER],
        ])
        .await;

    assert_eq!(lines, ["ok:", "err:denied:", "ok:", "ok:", "ok:true"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_free_interface_still_needs_a_running_plugin() {
    let env = Env::new().await;
    let running = acting(&env, env.ada, "main");
    let mut stale = running.clone();
    stale.digest = "0".repeat(64);

    for interface in ["log", "transactions", "types", "peers"] {
        let capability = format!("acloud:platform/{interface}@1.0.0");
        let mut c = env.capabilities.connection().await.unwrap();
        require::require(&mut c, &running, &capability)
            .await
            .unwrap();
        let refused = require::require(&mut c, &stale, &capability).await;
        assert!(
            matches!(refused, Err(CapabilityError::Denied)),
            "{interface}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transaction_without_one_open_is_an_error_value() {
    let env = Env::migrated().await;

    let lines = env.notes(&[&["commit"], &["begin"], &["begin"]]).await;

    assert!(lines[0].starts_with("err:invalid:"), "{lines:?}");
    assert!(lines[2].starts_with("err:invalid:"), "{lines:?}");
}

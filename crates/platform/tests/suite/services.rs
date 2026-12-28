use acloud_apps::ComponentGrant;
use acloud_apps::settings::SettingValue;
use acloud_base::Ask;
use acloud_base::audit::Filter;
use acloud_base::audit::search;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::plugin_store::redeclare_default;
use acloud_runtime::{Error, FaultKind};

use crate::harness::{Env, NOTES, OTHER, SCOPE};

#[tokio::test(flavor = "multi_thread")]
async fn identity_shows_the_actor_and_visible_people() {
    let env = Env::new().await;
    let ada = env.ada.to_string();
    let bob = env.bob.to_string();

    let lines = env
        .notes(&[&["whoami"], &["lookup", &bob, "999999", "nonsense"]])
        .await;

    assert_eq!(lines, [format!("ok:{ada}|Ada Lovelace"), "ok:Bob".into()]);
    let many: Vec<String> = (0..101).map(|n| n.to_string()).collect();
    let mut step = vec!["lookup"];
    step.extend(many.iter().map(String::as_str));
    let lines = env.notes(&[&step]).await;
    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
}

async fn assert_another_plugin_is_shut_out(env: &Env, share: &str) {
    let bob = env.bob.to_string();
    let foreign = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[
                &["grants", "page", "p1"],
                &["revoke", share],
                &["grant", "page", "p1", &bob, "read,write"],
            ],
        )
        .await;
    assert_eq!(foreign, ["err:denied:"; 3], "{foreign:?}");
    let written = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[&["check", NOTES, "page", "p1", "write"]],
        )
        .await;
    assert_eq!(written, ["ok:false"], "another plugin wrote for notes");
}

#[tokio::test(flavor = "multi_thread")]
async fn shares_are_written_only_for_the_calling_plugins_resources() {
    let env = Env::new().await;
    let bob = env.bob.to_string();

    let granted = env
        .notes(&[
            &["register", "page", "p1"],
            &["grant", "page", "p1", &bob, "read"],
            &["check", NOTES, "page", "p1", "share"],
        ])
        .await;
    assert_eq!(granted[0], "ok:", "{granted:?}");
    assert_eq!(granted[2], "ok:true", "the owner holds every action");
    let share = granted[1].strip_prefix("ok:").unwrap();

    let as_bob = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["check", NOTES, "page", "p1", "read"],
                &["check", NOTES, "page", "p1", "write"],
                &["grant", "page", "p1", &bob, "read,write"],
            ],
        )
        .await;
    assert_eq!(as_bob, ["ok:true", "ok:false", "err:denied:"]);

    assert_another_plugin_is_shut_out(&env, share).await;

    let other_tenant = env
        .run(
            NOTES,
            env.bob,
            "beta",
            &[&["check", NOTES, "page", "p1", "read"]],
        )
        .await;
    assert_eq!(other_tenant, ["ok:false"]);

    let revoked = env
        .notes(&[&["revoke", share], &["grants", "page", "p1"]])
        .await;
    assert_eq!(revoked[0], "ok:");
    assert!(!revoked[1].contains(&format!("user {bob}")), "{revoked:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_learns_the_address_of_the_cloud_without_a_slash_at_the_end() {
    let env = Env::new().await;

    assert_eq!(env.notes(&[&["address"]]).await, ["ok:https://cloud.test"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_are_declared_typed_and_written_by_operators_only() {
    let env = Env::new().await;
    assert_eq!(
        env.notes(&[&["get", "limit"], &["get", "label"]]).await,
        ["ok:5", "ok:none"]
    );
    let write = |value, user| {
        let capabilities = env.capabilities.clone();
        async move {
            capabilities
                .settings
                .write(SCOPE, NOTES, &[("limit".to_owned(), Some(value))], &user)
                .await
        }
    };
    assert!(
        write(SettingValue::Integer(9), env.cloud.by(env.bob))
            .await
            .is_err()
    );
    assert!(
        write(SettingValue::Text("9".into()), env.cloud.by(env.ada))
            .await
            .is_err()
    );
    write(SettingValue::Integer(9), env.cloud.by(env.ada))
        .await
        .unwrap();

    let lines = env.notes(&[&["get", "limit"], &["get", "secret"]]).await;
    let secret = env.notes(&[&["get", "token"]]).await;
    assert!(secret[0].starts_with("err:invalid:"), "{secret:?}");
    assert_eq!(lines[0], "ok:9");
    assert!(lines[1].starts_with("err:invalid:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_declaration_held_in_memory_is_read_again_once_its_row_changed() {
    let env = Env::new().await;
    assert_eq!(env.notes(&[&["get", "limit"]]).await, ["ok:5"]);
    assert_eq!(env.notes(&[&["get", "limit"]]).await, ["ok:5"]);

    redeclare_default(&env.cloud.db, "limit", "7")
        .await
        .unwrap();

    assert_eq!(env.notes(&[&["get", "limit"]]).await, ["ok:7"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_grant_holds_on_the_next_call_and_is_audited() {
    let env = Env::new().await;
    assert_eq!(env.notes(&[&["get", "label"]]).await, ["ok:none"]);
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "acloud:platform/config",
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

    let lines = env.notes(&[&["get", "label"], &["whoami"]]).await;

    assert_eq!(lines[0], "err:denied:");
    assert!(lines[1].starts_with("ok:"));
    let hops = env.audit.hops.lock().unwrap();
    let refused = hops
        .iter()
        .filter(|hop| hop.outcome == Err(Error::Refused(FaultKind::Denied)))
        .count();
    assert_eq!(refused, 1);
    assert_eq!(hops.len(), 3);
    assert!(hops.iter().all(|hop| hop.provider.is_none()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resource_without_shares_cannot_be_claimed_by_another_user() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    let lines = env
        .notes(&[
            &["grant", "page", "p9", &bob, "read"],
            &["register", "page", "p9"],
            &["grant", "page", "p9", &bob, "share,read"],
        ])
        .await;
    assert_eq!(lines[..2], ["err:denied:", "ok:"], "{lines:?}");
    let share = lines[2].strip_prefix("ok:").unwrap();
    env.notes(&[&["revoke", share]]).await;

    let claim = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["register", "page", "p9"],
                &["grant", "page", "p9", &bob, "share,read"],
                &["grants", "page", "p9"],
                &["transfer", "page", "p9", &bob],
                &["unregister", "page", "p9"],
            ],
        )
        .await;

    assert!(claim[0].starts_with("err:conflict:"), "{claim:?}");
    assert_eq!(claim[1..], ["err:denied:"; 4], "{claim:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ownership_moves_with_transfer_and_ends_with_unregister() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let lines = env
        .notes(&[
            &["register", "page", "p2"],
            &["grant", "page", "p2", &bob, "read"],
            &["transfer", "page", "p2", "999999"],
            &["transfer", "page", "p2", &bob],
            &["check", NOTES, "page", "p2", "write"],
            &["unregister", "page", "p2"],
        ])
        .await;
    assert!(lines[2].starts_with("err:invalid:"), "{lines:?}");
    assert_eq!(lines[3..], ["ok:", "ok:false", "err:denied:"], "{lines:?}");

    let owner = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["check", NOTES, "page", "p2", "write"],
                &["unregister", "page", "p2"],
                &["check", NOTES, "page", "p2", "read"],
                &["register", "page", "p2"],
                &["grants", "page", "p2"],
            ],
        )
        .await;

    assert_eq!(owner, ["ok:true", "ok:", "ok:false", "ok:", "ok:"]);
    let elsewhere = env
        .run(NOTES, env.ada, "beta", &[&["register", "page", "p2"]])
        .await;
    assert_eq!(elsewhere, ["ok:"], "each tenant owns its own {ada}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_plugins_do_can_be_read_in_the_audit_log() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    let lines = env
        .notes(&[
            &["register", "page", "a"],
            &["grant", "page", "a", &bob, "read"],
            &["transfer", "page", "a", &bob],
        ])
        .await;
    assert_eq!(lines[2], "ok:", "{lines:?}");
    let filter = Filter {
        action: Some("component.".into()),
        ..Filter::default()
    };

    let written = search(
        &mut env.cloud.base.connection().await.expect("connection"),
        &filter,
        &Ask::first(100),
    )
    .await;

    let written = written.unwrap().items;
    let share = written
        .iter()
        .find(|event| event.action == "component.share")
        .unwrap();
    assert_eq!(share.details.0["actions"], "[\"read\"]");
}

use acloud_core::capabilities::SettingValue;
use acloud_core::plugins::ComponentGrant;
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

#[tokio::test(flavor = "multi_thread")]
async fn shares_are_written_only_for_the_calling_plugins_resources() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());

    let granted = env
        .notes(&[
            &["grant", "page", "p1", &ada, "share"],
            &["grant", "page", "p1", &bob, "read"],
            &["check", NOTES, "page", "p1", "share"],
        ])
        .await;
    assert_eq!(granted[2], "ok:true", "{granted:?}");
    let share = granted[1].strip_prefix("ok:").unwrap();

    let as_bob = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["check", NOTES, "page", "p1", "read"],
                &["check", NOTES, "page", "p1", "write"],
                &["grant", "page", "p1", &bob, "write"],
            ],
        )
        .await;
    assert_eq!(as_bob, ["ok:true", "ok:false", "err:denied:"]);

    let foreign = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[
                &["grants", "page", "p1"],
                &["revoke", share],
                &["grant", "page", "p1", &bob, "write"],
                &["check", NOTES, "page", "p1", "write"],
            ],
        )
        .await;
    assert_eq!(foreign[..2], ["err:denied:", "err:denied:"], "{foreign:?}");
    assert_eq!(foreign[3], "ok:false", "another plugin wrote for notes");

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
                .write_setting(SCOPE, NOTES, "limit", Some(&value), user)
                .await
        }
    };
    assert!(write(SettingValue::Integer(9), env.bob).await.is_err());
    assert!(
        write(SettingValue::Text("9".into()), env.ada)
            .await
            .is_err()
    );
    write(SettingValue::Integer(9), env.ada).await.unwrap();

    let lines = env.notes(&[&["get", "limit"], &["get", "secret"]]).await;
    assert_eq!(lines[0], "ok:9");
    assert!(lines[1].starts_with("err:invalid:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_grant_holds_on_the_next_call_and_is_audited() {
    let env = Env::new().await;
    assert_eq!(env.notes(&[&["log", "hello\nworld"]]).await, ["ok:"]);
    let grant = ComponentGrant {
        scope: SCOPE,
        plugin: NOTES,
        capability: "acloud:platform/log",
        resource: None,
    };
    env.cloud
        .plugins
        .revoke_component_capability(&grant, None)
        .await
        .unwrap();

    let lines = env.notes(&[&["log", "again"], &["whoami"]]).await;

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

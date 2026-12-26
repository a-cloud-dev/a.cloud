use acloud_core::iam::{Condition, Effect, Kind, Resource, RuleFields};
use acloud_core::testing::plugin_store as store;

use crate::harness::{Env, NOTES};

fn deny(actions: &[&str]) -> RuleFields {
    RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: actions.iter().map(|action| (*action).to_owned()).collect(),
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

fn scoped(kind: Kind, id: i64) -> RuleFields {
    RuleFields {
        scope: Some(Resource { kind, id }),
        ..deny(&["plugin:notes:page:read"])
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_on_plugin_rights_only_denies_declared_actions_of_one_kind() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "r"]]).await;
    let resource = store::resource_number(&env.cloud.db, "main", NOTES, "r")
        .await
        .unwrap();
    let read = "plugin:notes:page:read";
    let allow = RuleFields {
        effect: Effect::Allow,
        ..deny(&[read])
    };
    let conditional = RuleFields {
        condition: Condition::RoleBelow("reader".into()),
        ..deny(&[read])
    };
    let refused = [
        ("allow", allow),
        ("condition", conditional),
        ("undeclared", deny(&["plugin:notes:page:erase"])),
        ("unknown plugin", deny(&["plugin:ghost:page:read"])),
        ("two plugins", deny(&[read, "plugin:other:page:read"])),
        ("core mixed in", deny(&[read, "files.node.read"])),
        ("foreign scope", scoped(Kind::Node, resource)),
        ("missing resource", scoped(Kind::Plugin, resource + 1000)),
        (
            "resource of another plugin",
            RuleFields {
                actions: vec!["plugin:other:page:read".into()],
                ..scoped(Kind::Plugin, resource)
            },
        ),
    ];

    for (why, fields) in refused {
        let outcome = env
            .cloud
            .iam
            .create_rule(&env.cloud.by(env.ada), &fields)
            .await;
        assert!(outcome.is_err(), "accepted: {why}");
    }
    let accepted = scoped(Kind::Plugin, resource);
    env.cloud
        .iam
        .create_rule(&env.cloud.by(env.ada), &accepted)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_deny_rule_holds_from_the_next_platform_call() {
    let env = Env::new().await;
    let check: &[&str] = &["check", NOTES, "page", "r", "read"];
    let before = env.notes(&[&["register", "page", "r"], check]).await;
    assert_eq!(before[1], "ok:true", "{before:?}");

    let rule = deny(&["plugin:notes:page:read"]);
    env.cloud
        .iam
        .create_rule(&env.cloud.by(env.ada), &rule)
        .await
        .unwrap();

    assert_eq!(env.notes(&[check]).await, ["ok:false"]);
}

use acloud_apps::ComponentGrant;
use acloud_base::rights::noting_rights;
use acloud_core::iam::By;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_core::testing::committed;
use acloud_core::testing::rights::raising_tables;
use acloud_rights::resources::{Grantee, LiveSubject, PeopleAsked, Resource, Watcher};
use acloud_rights::{Error as CapabilityError, Principal};

use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES, SCOPE, user};
use crate::lists::acting;
use crate::switching::turn;

const RAISING_TABLES: [&str; 19] = [
    "app_tokens",
    "exposure_policies",
    "iam_rules",
    "network_zones",
    "plugin_component_approvals",
    "plugin_component_artifacts",
    "plugin_component_authorities",
    "plugin_component_edges",
    "plugin_component_generations",
    "plugin_component_grants",
    "plugin_component_members",
    "plugin_component_publishers",
    "plugin_component_revoked_edges",
    "plugin_component_scopes",
    "plugin_servers",
    "plugin_sql_schemas",
    "plugins",
    "settings",
    "users",
];

pub(crate) fn page(id: &str) -> Resource {
    Resource {
        owner: NOTES.to_owned(),
        kind: "page".to_owned(),
        id: id.to_owned(),
    }
}

pub(crate) async fn watches(env: &Env, user: i64, id: &str) -> bool {
    let watcher = Watcher {
        tenant: "main",
        plugin: NOTES,
        user,
    };
    let subject = LiveSubject {
        kind: "page".to_owned(),
        id: id.to_owned(),
    };
    env.capabilities
        .resources
        .may_watch(watcher, &subject)
        .await
        .unwrap()
}

pub(crate) async fn deny(env: &Env, user: i64, action: &str) {
    let fields = RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec![format!("plugin:{NOTES}:page:{action}")],
        principal: Some(acloud_core::iam::Principal::User(user)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    env.cloud
        .iam
        .create_rule(&env.cloud.by(env.ada), &fields)
        .await
        .unwrap();
}

fn asked<'a>(id: &'a str) -> PeopleAsked<'a> {
    PeopleAsked {
        kind: "page",
        id,
        action: None,
        after: None,
        limit: 10,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_is_refused_or_left_out_by_every_way() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    env.notes(&[
        &["register", "page", "p"],
        &["grant", "page", "p", &bob, "read"],
    ])
    .await;
    set_disabled(&env, true).await;
    let theirs = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;

    let check = ways.check(&theirs, &page("p"), "read").await;
    let mine = ways.my_actions(&theirs, &page("p")).await;
    let list = ways.accessible(&theirs, "page", "read", None, 10).await;
    let by = acting(&env, env.ada, "main");
    let allowed = ways
        .allowed(&by, "page", "p", "read", std::slice::from_ref(&bob))
        .await
        .unwrap();
    let people = ways.people_of(&by, asked("p")).await.unwrap().people;

    assert!(matches!(check, Err(CapabilityError::Denied)));
    assert!(matches!(mine, Err(CapabilityError::Denied)));
    assert!(matches!(list, Err(CapabilityError::Denied)));
    assert!(allowed.is_empty());
    assert!(people.iter().all(|one| one.person != bob), "{people:?}");
    assert!(!watches(&env, env.bob, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_owner_changes_nothing_about_what_they_own() {
    let env = Env::new().await;
    let by = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "p").await.unwrap();
    let read = ["read".to_owned()];
    let given = ways
        .share(&by, "page", "p", Grantee::User(env.ada), &read)
        .await
        .unwrap();
    set_disabled(&env, true).await;

    let share = ways.share(&by, "page", "p", Grantee::Everyone, &read).await;
    let listed = ways.shares(&by, "page", "p").await;
    let revoked = ways.revoke_share(&by, given.id).await;
    let moved = ways.transfer(&by, "page", "p", env.ada).await;
    let removed = ways.unregister(&by, "page", "p").await;

    assert!(matches!(share, Err(CapabilityError::Denied)));
    assert!(matches!(listed, Err(CapabilityError::Denied)));
    assert!(matches!(revoked, Err(CapabilityError::Denied)));
    assert!(matches!(moved, Err(CapabilityError::Denied)));
    assert!(matches!(removed, Err(CapabilityError::Denied)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subject_nobody_registered_passes_the_watching_and_nothing_else() {
    let env = Env::new().await;
    let ada = env.ada.to_string();

    let lines = env
        .notes(&[
            &["notify", "shared", "nothing", "", &ada],
            &["check", NOTES, "page", "nothing", "read"],
            &["allowed", "page", "nothing", "read", &ada],
        ])
        .await;

    assert!(watches(&env, env.bob, "nothing").await);
    assert_eq!(lines, ["ok:0", "ok:false", "err:not-found:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_does_not_watch_even_what_nobody_registered() {
    let env = Env::new().await;
    assert!(watches(&env, env.bob, "nothing").await);

    set_disabled(&env, true).await;

    assert!(!watches(&env, env.bob, "nothing").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn several_subjects_need_a_right_on_each_and_none_names_nobody() {
    let env = Env::new().await;
    let bob = env.bob.to_string();

    let lines = env
        .notes(&[
            &["register", "page", "p"],
            &["register", "page", "q"],
            &["grant", "page", "p", &bob, "read"],
            &["notify", "shared", "p+q", "", &bob],
            &["grant", "page", "q", &bob, "read"],
            &["notify", "shared", "p+q", "", &bob],
        ])
        .await;

    assert_eq!([&lines[3], &lines[5]], ["ok:0", "ok:1"], "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_service_of_the_app_asks_without_a_person() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "p"]]).await;
    let ways = &env.capabilities.resources;
    let mut job = acting(&env, env.ada, "main");
    job.principal = Principal::Service(NOTES.to_owned());
    let mut stranger = job.clone();
    stranger.principal = Principal::Service("other".to_owned());
    let nobody: [String; 0] = [];

    assert!(
        ways.allowed(&job, "page", "p", "read", &nobody)
            .await
            .is_ok()
    );
    assert!(ways.people_of(&job, asked("p")).await.is_ok());
    assert!(ways.check(&job, &page("p"), "read").await.is_err());
    assert!(ways.my_actions(&job, &page("p")).await.is_err());
    assert!(
        ways.accessible(&job, "page", "read", None, 1)
            .await
            .is_err()
    );
    assert!(ways.shares(&job, "page", "p").await.is_err());
    assert!(ways.people_of(&stranger, asked("p")).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_a_group_counts_at_the_next_call() {
    let env = Env::new().await;
    let group = acloud_core::testing::groups::create(&env.cloud, "editors")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, group.id, &[env.bob])
        .await
        .unwrap();
    let grantee = format!("group:{}", group.id);
    env.notes(&[
        &["register", "page", "p"],
        &["grant", "page", "p", &grantee, "read"],
    ])
    .await;
    let theirs = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;
    assert!(ways.check(&theirs, &page("p"), "read").await.unwrap());

    acloud_core::testing::groups::set_members(&env.cloud, group.id, &[])
        .await
        .unwrap();

    assert!(!ways.check(&theirs, &page("p"), "read").await.unwrap());
    let list = ways.accessible(&theirs, "page", "read", None, 10).await;
    assert!(list.unwrap().resources.is_empty());
    assert!(!watches(&env, env.bob, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn pages_stay_full_and_in_order_when_a_rule_hides_entries() {
    let env = Env::new().await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    let ids: Vec<String> = (0..12).map(|number| format!("p{number:02}")).collect();
    for id in &ids {
        ways.register(&by, "page", id).await.unwrap();
    }
    for hidden in ["p01", "p02", "p06"] {
        let number = acloud_core::testing::plugin_store::resource_number(
            &env.cloud.db,
            "main",
            NOTES,
            hidden,
        )
        .await
        .unwrap();
        let fields = RuleFields {
            name: "keep out".into(),
            description: String::new(),
            effect: Effect::Deny,
            actions: vec![format!("plugin:{NOTES}:page:read")],
            principal: None,
            scope: Some(acloud_core::iam::Resource {
                kind: acloud_core::iam::Kind::Plugin,
                id: number,
            }),
            condition: Condition::Always,
            enabled: true,
        };
        env.cloud
            .iam
            .create_rule(&env.cloud.by(env.ada), &fields)
            .await
            .unwrap();
    }

    let mut pages = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let found = ways
            .accessible(&by, "page", "read", after.as_deref(), 4)
            .await
            .unwrap();
        let shown: Vec<String> = found.resources.into_iter().map(|one| one.id).collect();
        pages.push(shown.join(" "));
        after = found.next;
        if after.is_none() {
            break;
        }
    }

    assert_eq!(pages, ["p00 p03 p04 p05", "p07 p08 p09 p10", "p11"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn every_write_of_a_right_is_noted_for_the_answer_to_wait_for() {
    let env = Env::new().await;
    let third = user(&env.cloud, "carol", "Carol", false).await;
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "acloud:platform/config",
        resource: None,
    };

    let (_, disabled) = noting_rights(set_disabled(&env, true)).await;
    let (_, ruled) = noting_rights(deny(&env, env.bob, "read")).await;
    let (_, revoked) = noting_rights(committed(&env.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Revoke(grant),
            &By::System("test"),
        )
        .await
    }))
    .await;
    let (_, switched) = noting_rights(turn(&env.cloud, NOTES, false)).await;
    let (_, password) = noting_rights(env.cloud.users.change_password(
        third,
        "another-test-password-8".to_owned(),
        acloud_core::users::PasswordBy::Owner { keep_apps: true },
    ))
    .await;

    for (what, raise) in [
        ("disabling a person", disabled),
        ("a rule", ruled),
        ("a withdrawn grant", revoked),
        ("switching an app off", switched),
        ("a new password", password),
    ] {
        assert!(raise.is_some(), "{what}");
    }
    assert_eq!(raising_tables(&env.cloud.db).await.unwrap(), RAISING_TABLES);
}

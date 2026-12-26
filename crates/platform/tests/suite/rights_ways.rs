use acloud_core::capabilities::{Grantee, Resource};
use acloud_core::testing::plugin_store as store;

use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES, user};
use crate::lists::{World, acting, generated};
use crate::rights_rules::page;

const ACTIONS: [&str; 4] = ["share", "read", "write", "delete"];

async fn explained(env: &Env, user: i64, id: &str, action: &str) -> bool {
    let number = store::resource_number(&env.cloud.db, "main", NOTES, id)
        .await
        .unwrap();
    let resource = acloud_core::iam::Resource {
        kind: acloud_core::iam::Kind::Plugin,
        id: number,
    };
    let action = format!("plugin:{NOTES}:page:{action}");
    env.cloud
        .iam
        .explain(&env.cloud.by(env.ada), user, &action, resource)
        .await
        .unwrap()
        .decision
        .allowed
}

async fn with_things_for_everyone() -> World {
    let world = generated().await;
    let env = &world.env;
    let erin = user(&env.cloud, "erin", "Erin", false).await;
    let by = acting(env, erin, "main");
    for (id, action) in [("all-read", "read"), ("all-write", "write")] {
        env.capabilities
            .resources
            .register(&by, "page", id)
            .await
            .unwrap();
        let actions = ["read", action].map(str::to_owned);
        env.capabilities
            .resources
            .share(&by, "page", id, Grantee::Everyone, &actions)
            .await
            .unwrap();
    }
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn my_actions_and_the_explorer_answer_like_the_check() {
    let world = with_things_for_everyone().await;
    let env = &world.env;
    for user in world.people.clone() {
        let mut checked = world.checked(user).await;
        for id in ["all-read", "all-write"] {
            let by = acting(env, user, "main");
            let mut may = Vec::new();
            for action in ACTIONS {
                let holds = env
                    .capabilities
                    .resources
                    .check(&by, &page(id), action)
                    .await;
                if holds.unwrap() {
                    may.push(action.to_owned());
                }
            }
            checked.insert(id.to_owned(), may);
        }
        let by = acting(env, user, "main");
        for (id, may) in &checked {
            let resource: Resource = page(id);
            let mine = env
                .capabilities
                .resources
                .my_actions(&by, &resource)
                .await
                .unwrap();
            assert_eq!(&mine, may, "{user} {id}");
            for action in ACTIONS {
                let expected = may.iter().any(|held| held == action);
                let said = explained(env, user, id, action).await;
                assert_eq!(said, expected, "{user} {id} {action}");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_explorer_refuses_a_disabled_person_like_every_way() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    env.notes(&[
        &["register", "page", "p"],
        &["grant", "page", "p", &bob, "read"],
    ])
    .await;

    set_disabled(&env, true).await;

    let theirs = acting(&env, env.bob, "main");
    let check = env
        .capabilities
        .resources
        .check(&theirs, &page("p"), "read")
        .await;
    assert!(check.is_err());
    assert!(!explained(&env, env.bob, "p", "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_way_says_yes_to_an_action_nobody_declared() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "p"]]).await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;

    let checked = ways.check(&by, &page("p"), "erase").await.unwrap();
    let mine = ways.my_actions(&by, &page("p")).await.unwrap();
    let listed = ways.accessible(&by, "page", "erase", None, 1).await;
    let nobody: [String; 0] = [];
    let allowed = ways.allowed(&by, "page", "p", "erase", &nobody).await;

    assert!(!checked);
    assert!(!mine.iter().any(|action| action == "erase"));
    assert!(listed.is_err() && allowed.is_err());
}

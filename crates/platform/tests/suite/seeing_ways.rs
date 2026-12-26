use acloud_core::capabilities::authorization::room_rights;
use acloud_core::capabilities::{Grantee, PeopleAsked, Watcher};

use crate::guest::guest;
use crate::harness::{Env, NOTES};
use crate::lists::acting;
use crate::rights_rules::{deny, page, watches};

async fn may_anything(env: &Env, user: i64, share: i64) -> Vec<(&'static str, bool)> {
    let theirs = acting(env, user, "main");
    let by = acting(env, env.ada, "main");
    let ways = &env.capabilities.resources;
    let (id, resource) = (user.to_string(), page("p"));
    let asked = PeopleAsked {
        kind: "page",
        id: "p",
        action: None,
        after: None,
        limit: 10,
    };
    let watcher = Watcher {
        tenant: "main",
        plugin: NOTES,
        user,
    };
    let digest = blake3::hash(guest()).to_hex().to_string();
    let room = room_rights(&ways, watcher, &digest, ("page", "p"))
        .await
        .unwrap();
    let mine = ways.my_actions(&theirs, &resource).await.unwrap();
    let listed = ways.accessible(&theirs, "page", "write", None, 10).await;
    let asked_about = std::slice::from_ref(&id);
    let allowed = ways.allowed(&by, "page", "p", "write", asked_about).await;
    let people = ways.people_of(&by, asked).await.unwrap_or_default().people;
    let actions = ["read", "write"].map(str::to_owned);
    vec![
        (
            "check",
            ways.check(&theirs, &resource, "write").await.unwrap(),
        ),
        ("my_actions", !mine.is_empty()),
        ("allowed", !allowed.unwrap_or_default().is_empty()),
        ("accessible", !listed.unwrap().resources.is_empty()),
        ("people", people.iter().any(|one| one.person == id)),
        ("room", room.read || room.write),
        ("watching", watches(env, user, "p").await),
        (
            "listing shares",
            ways.shares(&theirs, "page", "p").await.is_ok(),
        ),
        (
            "granting",
            ways.share(&theirs, "page", "p", Grantee::Everyone, &actions)
                .await
                .is_ok(),
        ),
        ("revoking", ways.revoke_share(&theirs, share).await.is_ok()),
        (
            "unregistering",
            ways.unregister(&theirs, "page", "p").await.is_ok(),
        ),
    ]
}

async fn shared_page(env: &Env) -> i64 {
    let by = acting(env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "p").await.unwrap();
    let all = ["share", "read", "write", "delete"].map(str::to_owned);
    ways.share(&by, "page", "p", Grantee::User(env.bob), &all)
        .await
        .unwrap();
    let other = ["read", "write"].map(str::to_owned);
    ways.share(&by, "page", "p", Grantee::Everyone, &other)
        .await
        .unwrap()
        .id
}

#[tokio::test(flavor = "multi_thread")]
async fn who_may_not_see_a_thing_holds_nothing_on_it_in_any_way() {
    for of_the_owner in [false, true] {
        let env = Env::new().await;
        let share = shared_page(&env).await;
        let user = if of_the_owner { env.ada } else { env.bob };

        deny(&env, user, "read").await;

        let holding: Vec<&str> = may_anything(&env, user, share)
            .await
            .into_iter()
            .filter_map(|(way, holds)| holds.then_some(way))
            .collect();
        assert!(holding.is_empty(), "owner {of_the_owner}: {holding:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn who_sees_it_is_answered_by_every_way_an_owner_is_not_needed_for() {
    let env = Env::new().await;
    let share = shared_page(&env).await;

    let refused: Vec<&str> = may_anything(&env, env.bob, share)
        .await
        .into_iter()
        .filter_map(|(way, holds)| (!holds).then_some(way))
        .collect();

    assert_eq!(refused, ["unregistering"]);
}

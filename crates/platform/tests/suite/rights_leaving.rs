use std::time::{Duration, Instant};

use acloud_core::testing::pending_rights as pending;
use acloud_core::users::deletion::Fate;
use acloud_runtime::Identity;

use crate::farewells::Leaving;
use crate::harness::{Env, NOTES, SCOPE};

async fn handled(world: &Leaving, steps: &[&[&str]]) -> Vec<String> {
    let mut call = world.env.invocation(NOTES, world.env.ada, SCOPE, steps);
    call.caller.identity = Identity::Service(NOTES.into());
    world.env.call(call, Duration::from_secs(30)).await.unwrap()
}

async fn with_a_spare_thing() -> Leaving {
    let world = before_the_removal().await;
    world.remove(Fate::Keep).await;
    world
}

async fn before_the_removal() -> Leaving {
    let world = Leaving::new().await;
    world.env.migrate(NOTES).await;
    let step: &[&str] = &["register", "page", "spare"];
    let made = world.env.run(NOTES, world.env.bob, SCOPE, &[step]).await;
    assert!(made[0].starts_with("ok:"), "{made:?}");
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_is_left_while_the_change_of_another_waits() {
    let world = with_a_spare_thing().await;
    let event = world.event().await;
    let steps: &[&[&str]] = &[
        &["let-go", &event, "page", "own"],
        &["x", "SELECT 1"],
        &["begin"],
        &["let-go", &event, "page", "alone"],
        &["leave", &event, "page", "spare", "a form", ""],
        &["commit"],
    ];

    let said = handled(&world, steps).await;

    assert!(said.iter().all(|line| line.starts_with("ok:")), "{said:?}");
    assert!(!world.exists("alone").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_whose_own_change_waits_is_not_left() {
    let world = with_a_spare_thing().await;
    let event = world.event().await;
    let steps: &[&[&str]] = &[
        &["begin"],
        &["let-go", &event, "page", "spare"],
        &["leave", &event, "page", "spare", "a form", ""],
    ];

    let said = handled(&world, steps).await;

    assert!(said[2].starts_with("err:invalid"), "{said:?}");
}

async fn let_go_of(count: i32) -> Duration {
    let world = before_the_removal().await;
    let db = &world.env.cloud.db;
    let made = pending::copies_of(db, "spare", count - 1).await.unwrap();
    assert_eq!(made, u64::try_from(count - 1).unwrap());
    world.remove(Fate::Keep).await;
    let event = world.event().await;
    let ids: Vec<String> = (1..count).map(|n| format!("spare-{n}")).collect();
    let mut steps: Vec<Vec<&str>> = vec![vec!["x", "SELECT 1"], vec!["begin"]];
    steps.push(vec!["let-go", &event, "page", "spare"]);
    let lets = ids.iter().map(|id| vec!["let-go", &event, "page", id]);
    steps.extend(lets);
    steps.push(vec!["things", &event, "", "100"]);
    steps.push(vec!["commit"]);
    let steps: Vec<&[&str]> = steps.iter().map(Vec::as_slice).collect();
    let started = Instant::now();

    let said = handled(&world, &steps).await;

    let failed = said.iter().position(|line| !line.starts_with("ok:"));
    let at = failed.map(|at| (at, said[at].clone(), started.elapsed()));
    assert_eq!(at, None, "of {}", steps.len());
    assert!(!world.exists(&format!("spare-{}", count - 1)).await);
    let shown = &said[said.len() - 2];
    assert!(!shown.contains("spare"), "{shown}");
    started.elapsed()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_farewell_lets_go_of_more_things_than_one_request_may_change() {
    let_go_of(1_200).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn measure_a_farewell_of_5000_things() {
    let taken = let_go_of(5_000).await;
    println!("5000 things: {taken:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guard_that_waits_holds_nothing_back() {
    let env = Env::new().await;
    let ways = &env.capabilities.resources;
    let by = crate::lists::acting(&env, env.ada, "main");
    ways.register(&by, "list", "l").await.unwrap();
    ways.register(&by, "page", "open").await.unwrap();
    let mut change = acloud_rights::resources::Change::default();
    let said = acloud_rights::resources::Write::Guard {
        kind: "list".into(),
        id: "l".into(),
        guard: crate::rights_checked::guard_needing("open"),
    };

    ways.pend(&by, &mut change, said).await.unwrap();

    assert!(!change.holds("list", "l"));
    let shared = acloud_rights::resources::Write::Unregister {
        kind: "page".into(),
        id: "open".into(),
    };
    ways.pend(&by, &mut change, shared).await.unwrap();
    assert!(change.holds("page", "open"));
}

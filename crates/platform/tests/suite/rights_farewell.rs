use std::time::Duration;

use acloud_core::users::deletion::Fate;
use acloud_rights::Error;
use acloud_rights::resources::{Change, Touched, Write};
use acloud_runtime::Identity;

use crate::farewells::Leaving;
use crate::harness::{NOTES, SCOPE};
use crate::lists::acting;

async fn handler(world: &Leaving, steps: &[&[&str]]) -> Vec<String> {
    let mut call = world.env.invocation(NOTES, world.env.ada, SCOPE, steps);
    call.caller.identity = Identity::Service(NOTES.into());
    world.env.call(call, Duration::from_secs(60)).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_farewell_gives_and_lets_go_in_a_transaction_happens_with_its_commit() {
    let world = Leaving::new().await;
    let dave = world.dave.to_string();
    world.remove(Fate::ToUser(world.dave)).await;
    let event = world.event().await;
    let things: &[&str] = &["things", &event, "", "10"];
    let give: &[&str] = &["hand-over", &event, "page", "own", &dave];
    let drop: &[&str] = &["let-go", &event, "page", "alone"];
    let before = handler(&world, &[things]).await;

    let back = handler(
        &world,
        &[&["begin"], give, drop, things, &["rollback"], things],
    )
    .await;

    assert_eq!(back[1..3], ["ok:", "ok:"], "{back:?}");
    assert!(
        !back[3].contains("page own ") && !back[3].contains("alone"),
        "{back:?}"
    );
    assert_eq!(back[5], before[0]);
    assert!(world.exists("alone").await);
    assert!(!world.holds(world.dave, "own", "read").await);

    let on = handler(&world, &[&["begin"], give, drop, &["commit"], things]).await;

    assert_eq!(on[..4], ["ok:"; 4], "{on:?}");
    assert_eq!(on[4], back[3]);
    assert!(!world.exists("alone").await);
    assert!(world.holds(world.dave, "own", "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_transaction_changes_at_most_500_rows_of_rights() {
    let world = Leaving::new().await;
    let by = acting(&world.env, world.env.ada, "main");
    let ways = &world.env.capabilities.resources;
    let held = |n: usize| Touched {
        kind: "page".into(),
        id: format!("held-{n}"),
        after: serde_json::json!({"shares": []}),
        ..Touched::default()
    };
    let mut change = Change::default();
    change.resources = (0..500).map(held).collect();
    let one_more = Write::Register {
        kind: "page".into(),
        id: "more".into(),
    };

    let refused = ways.pend(&by, &mut change, one_more).await;

    assert!(matches!(refused, Err(Error::Limit(_))), "{refused:?}");
    assert_eq!(change.resources.len(), 500);
}

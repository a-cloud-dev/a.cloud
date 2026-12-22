use std::sync::Arc;

use acloud_runtime::*;

use crate::{
    fixtures,
    world::{World, call, caller},
};

async fn over(provider: Vec<u8>, calls: &[&str], limits: Limits) -> Arc<World> {
    let world = World::new(limits).await;
    let front = fixtures::relay("front", calls);
    world
        .prepare(
            "g",
            &[("a", &front), ("b", &provider)],
            &[("a", "tally", "b")],
        )
        .await
        .unwrap();
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_keeps_its_instance_within_one_request_only() {
    let provider = fixtures::counter("tally");
    let world = over(provider, &["tally", "tally"], Limits::default()).await;

    for _ in 0..3 {
        assert_eq!(
            world.number(call("g", "a", "front", 1)).await,
            Ok(3_000_002)
        );
    }
    assert_eq!(world.runtime.stats().live_stores, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_users_never_see_each_others_guest_state() {
    let provider = fixtures::counter("tally");
    let world = over(provider, &["tally", "tally", "tally"], Limits::default()).await;

    let calls = (0..24u32).map(|x| {
        let world = world.clone();
        tokio::spawn(async move {
            let mut request = call("g", "a", "front", 0);
            request.caller = caller(if x % 2 == 0 { "ada" } else { "bob" });
            world.number(request).await
        })
    });

    for handle in calls.collect::<Vec<_>>() {
        assert_eq!(handle.await.unwrap(), Ok(6_000_001));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_trap_in_a_reused_instance_discards_it() {
    let provider = fixtures::leaf(
        "tally",
        "(global $calls (mut i32) (i32.const 0))",
        "global.get $calls i32.const 1 i32.add global.set $calls
         global.get $calls i32.const 2 i32.eq local.get $x i32.and
         if unreachable end
         local.get $x",
    );
    let world = over(provider, &["tally", "tally"], Limits::default()).await;

    let trapped = world.number(call("g", "a", "front", 1)).await;
    let clean = world.number(call("g", "a", "front", 0)).await;

    assert!(matches!(trapped, Err(Error::Trap(_))), "{trapped:?}");
    assert_eq!(clean, Ok(1));
    assert_eq!(world.runtime.stats().live_stores, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn different_call_paths_get_instances_of_their_own() {
    let world = World::default().await;
    let top = fixtures::relay("top", &["left", "tally"]);
    let left = fixtures::relay("left", &["tally"]);
    let tally = fixtures::counter("tally");
    world
        .prepare(
            "g",
            &[("a", &top), ("b", &left), ("c", &tally)],
            &[("a", "left", "b"), ("a", "tally", "c"), ("b", "tally", "c")],
        )
        .await
        .unwrap();

    assert_eq!(world.number(call("g", "a", "top", 0)).await, Ok(2_000_002));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reused_instance_gets_the_fuel_of_each_call() {
    let provider = fixtures::burn("tally");
    let world = over(provider, &["tally", "tally"], Limits::default()).await;

    let reply = world.run(call("g", "a", "front", 1000)).await.unwrap();

    let hops = world.audit.records();
    assert!(hops[0].fuel_used > 1000);
    assert!(hops[1].fuel_used >= hops[0].fuel_used);
    assert!(reply.fuel_used > hops[0].fuel_used + hops[1].fuel_used);
}

#[tokio::test(flavor = "multi_thread")]
async fn kept_instances_never_exceed_the_stores_a_chain_may_hold() {
    let world = World::new(Limits {
        max_call_depth: 3,
        max_concurrent_calls: 1,
        ..Limits::default()
    })
    .await;
    let names = ["one", "two", "three", "four", "five"];
    let front = fixtures::relay("front", &["one", "two", "three", "four", "five", "one"]);
    let providers: Vec<Vec<u8>> = names.iter().map(|name| fixtures::plus(name, 1)).collect();
    let mut plugins: Vec<(&str, &[u8])> = vec![("a", &front)];
    plugins.extend(
        names
            .iter()
            .zip(&providers)
            .map(|(name, bytes)| (*name, bytes.as_slice())),
    );
    let edges: Vec<(&str, &str, &str)> = names.iter().map(|name| ("a", *name, *name)).collect();
    world.prepare("g", &plugins, &edges).await.unwrap();

    assert_eq!(world.number(call("g", "a", "front", 0)).await, Ok(7));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_revoked_between_two_calls_of_one_request_stops_the_second() {
    let provider = fixtures::counter("tally");
    let world = over(provider, &["tally", "tally"], Limits::default()).await;
    world.authorizer.allow_only(1);

    let result = world.number(call("g", "a", "front", 1)).await;

    assert_eq!(result, Err(Error::Denied("grant revoked".into())));
    assert_eq!(world.authorizer.seen().len(), 2);
    assert_eq!(world.runtime.stats().live_stores, 0);
}

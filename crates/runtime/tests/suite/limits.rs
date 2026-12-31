use std::time::Duration;

use crate::{
    fixtures,
    world::{World, budget, call},
};
use acloud_runtime::*;
use tokio_util::sync::CancellationToken;

async fn alone(limits: Limits, bytes: Vec<u8>) -> std::sync::Arc<World> {
    let world = World::new(limits).await;
    world.prepare("g", &[("a", &bytes)], &[]).await.unwrap();
    world
}

async fn over(limits: Limits, provider: Vec<u8>, calls: &[&str]) -> std::sync::Arc<World> {
    let world = World::new(limits).await;
    let a = fixtures::relay("front", calls);
    world
        .prepare("g", &[("a", &a), ("b", &provider)], &[("a", "back", "b")])
        .await
        .unwrap();
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn guest_memory_is_bounded_per_store() {
    let limits = Limits {
        max_store_memory_bytes: 4 * 1024 * 1024,
        ..Limits::default()
    };
    let world = alone(limits, fixtures::grow("front")).await;

    assert_eq!(world.number(call("g", "a", "front", 8)).await, Ok(8));
    let result = world.number(call("g", "a", "front", 100)).await;

    assert_eq!(result, Err(Error::Budget(Resource::Memory)));
}

#[tokio::test(flavor = "multi_thread")]
async fn fuel_and_deadline_stop_a_spinning_guest() {
    let limits = Limits {
        max_fuel: u64::MAX,
        ..Limits::default()
    };
    let world = over(limits, fixtures::spin("back"), &["back"]).await;
    let request = call("g", "a", "front", 0);
    let mut short = budget();
    short.fuel = 1_000_000;

    let starved = world
        .runtime
        .invoke(request.clone(), short, CancellationToken::new())
        .await;
    let late = world
        .runtime
        .invoke(
            request,
            Budget {
                timeout: Duration::from_millis(200),
                fuel: u64::MAX,
                value_bytes: None,
            },
            CancellationToken::new(),
        )
        .await;

    assert_eq!(starved, Err(Error::Budget(Resource::Fuel)));
    assert_eq!(late, Err(Error::Deadline));
    let outcomes: Vec<_> = world
        .audit
        .records()
        .iter()
        .map(|r| r.outcome.clone())
        .collect();
    assert_eq!(
        outcomes,
        [Err(Error::Budget(Resource::Fuel)), Err(Error::Deadline)]
    );
    assert!(world.audit.records()[0].fuel_used > 900_000);
    assert_eq!(world.runtime.stats().live_stores, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_whole_chain_shares_one_fuel_budget() {
    let world = over(Limits::default(), fixtures::burn("back"), &["back", "back"]).await;
    let request = call("g", "a", "front", 100_000);
    let full = world.run(request.clone()).await.unwrap().fuel_used;
    let hops = world.audit.records();
    let (first, second) = (hops[0].fuel_used, hops[1].fuel_used);
    assert!(first > 0 && full >= first + second);

    let mut tight = budget();
    tight.fuel = full - first / 2;
    let result = world
        .runtime
        .invoke(request, tight, CancellationToken::new())
        .await;

    assert_eq!(result, Err(Error::Budget(Resource::Fuel)));
}

#[tokio::test(flavor = "multi_thread")]
async fn call_depth_and_hop_count_are_bounded() {
    let limits = Limits {
        max_call_depth: 2,
        ..Limits::default()
    };
    let world = World::new(limits).await;
    let a = fixtures::relay("front", &["middle"]);
    let b = fixtures::relay("middle", &["back"]);
    let c = fixtures::plus("back", 1);
    world
        .prepare(
            "g",
            &[("a", &a), ("b", &b), ("c", &c)],
            &[("a", "middle", "b"), ("b", "back", "c")],
        )
        .await
        .unwrap();

    let deep = world.number(call("g", "a", "front", 1)).await;

    assert_eq!(deep, Err(Error::Budget(Resource::CallDepth)));
    let limits = Limits {
        max_hops: 2,
        ..Limits::default()
    };
    let chatty = over(limits, fixtures::plus("back", 1), &["back", "back", "back"]).await;
    let result = chatty.number(call("g", "a", "front", 1)).await;
    assert_eq!(result, Err(Error::Budget(Resource::Hops)));
}

#[tokio::test(flavor = "multi_thread")]
async fn oversized_arguments_are_refused_before_any_hop() {
    let limits = Limits {
        max_value_bytes: 1024,
        ..Limits::default()
    };
    let world = World::new(limits).await;
    let a = fixtures::text_relay("front", "back");
    let b = fixtures::echo("back");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    let mut request = call("g", "a", "front", 0);
    request.args = vec![Val::String("x".repeat(2000))];

    let result = world.run(request).await;

    assert_eq!(result, Err(Error::Budget(Resource::ValueSize)));
    assert!(world.audit.records().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_trap_is_typed_and_leaves_nothing_behind() {
    let provider = fixtures::leaf("back", "", "unreachable");
    let world = over(Limits::default(), provider, &["back"]).await;

    let result = world.number(call("g", "a", "front", 1)).await;

    assert!(matches!(result, Err(Error::Trap(_))), "{result:?}");
    assert!(world.audit.records()[0].fuel_used > 0);
    assert_eq!(world.runtime.stats().live_stores, 0);
    assert_eq!(world.runtime.stats().running_calls, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_provider_result_does_not_cross_the_hop() {
    let limits = Limits {
        max_value_bytes: 1024,
        ..Limits::default()
    };
    let world = World::new(limits).await;
    let a = fixtures::text_relay("front", "back");
    let b = fixtures::flood("back", 4000);
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    let mut request = call("g", "a", "front", 0);
    request.args = vec![Val::String("small".into())];

    let result = world.run(request).await;

    assert_eq!(result, Err(Error::Budget(Resource::ValueSize)));
    let records = world.audit.records();
    assert_eq!(records[0].outcome, Err(Error::Budget(Resource::ValueSize)));
}

#[tokio::test(flavor = "multi_thread")]
async fn declared_tables_and_memories_beyond_the_store_limits_are_refused() {
    let limits = Limits {
        max_store_memory_bytes: 1024 * 1024,
        max_table_elements: 100,
        ..Limits::default()
    };
    let world = World::new(limits).await;
    let table = fixtures::leaf("front", "(table 101 funcref)", "local.get $x");
    let memory = fixtures::leaf("front", "(memory $extra 17)", "local.get $x");

    for bytes in [table, memory] {
        let result = world.prepare("g", &[("a", &bytes)], &[]).await;

        assert!(matches!(result, Err(Error::Incompatible(_))), "{result:?}");
    }
}

const PAGES_PER_MIB: u32 = 16;

fn shared_memory() -> Limits {
    Limits {
        max_store_memory_bytes: 8 * 1024 * 1024,
        max_total_memory_bytes: 8 * 1024 * 1024,
        ..Limits::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_guests_cannot_exceed_the_total_memory_budget() {
    let world = World::new(shared_memory()).await;
    let a = fixtures::grow_then_relay("front", "back", 5 * PAGES_PER_MIB);
    let b = fixtures::plus("back", 1);
    let c = fixtures::grow("front");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    world.prepare("h", &[("c", &c)], &[]).await.unwrap();
    let greedy = call("h", "c", "front", 5 * PAGES_PER_MIB);
    let hold = world.authorizer.hold_consumer("a");
    let holder = tokio::spawn({
        let world = world.clone();
        async move { world.number(call("g", "a", "front", 1)).await }
    });
    hold.reached.acquire().await.unwrap().forget();

    let refused = world.number(greedy.clone()).await;
    hold.release.add_permits(1);

    assert_eq!(refused, Err(Error::Overloaded(Limit::Memory)));
    assert_eq!(holder.await.unwrap(), Ok(2));
    assert_eq!(world.number(greedy).await, Ok(5 * PAGES_PER_MIB));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hop_draws_on_the_same_total_memory_budget() {
    let world = World::new(shared_memory()).await;
    let a = fixtures::grow_then_relay("front", "back", 5 * PAGES_PER_MIB);
    let b = fixtures::grow("back");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();

    let fits = world.number(call("g", "a", "front", PAGES_PER_MIB)).await;
    let refused = world
        .number(call("g", "a", "front", 5 * PAGES_PER_MIB))
        .await;

    assert_eq!(fits, Ok(PAGES_PER_MIB));
    assert_eq!(refused, Err(Error::Overloaded(Limit::Memory)));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_at_its_share_of_the_memory_leaves_the_rest_to_others() {
    let world = World::new(Limits {
        max_total_memory_bytes: 16 * 1024 * 1024,
        max_plugin_memory_bytes: 8 * 1024 * 1024,
        ..shared_memory()
    })
    .await;
    let a = fixtures::grow_then_relay("front", "back", 5 * PAGES_PER_MIB);
    let b = fixtures::plus("back", 1);
    let c = fixtures::grow("front");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    world.prepare("h", &[("c", &c)], &[]).await.unwrap();
    let hold = world.authorizer.hold_consumer("a");
    let holder = tokio::spawn({
        let world = world.clone();
        async move { world.number(call("g", "a", "front", 1)).await }
    });
    hold.reached.acquire().await.unwrap().forget();

    let same_app = world.number(call("g", "a", "front", 1)).await;
    let other = world
        .number(call("h", "c", "front", 5 * PAGES_PER_MIB))
        .await;
    hold.release.add_permits(2);

    assert_eq!(same_app, Err(Error::Overloaded(Limit::PluginMemory)));
    assert_eq!(other, Ok(5 * PAGES_PER_MIB));
    assert_eq!(holder.await.unwrap(), Ok(2));
    assert_eq!(world.number(call("g", "a", "front", 1)).await, Ok(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_with_a_server_of_its_own_may_use_the_memory_of_all() {
    let world = World::new(Limits {
        max_total_memory_bytes: 16 * 1024 * 1024,
        max_plugin_memory_bytes: 4 * 1024 * 1024,
        ..shared_memory()
    })
    .await;
    let c = fixtures::grow("front");
    world.prepare("h", &[("c", &c)], &[]).await.unwrap();
    let large = call("h", "c", "front", 5 * PAGES_PER_MIB);

    let refused = world.number(large.clone()).await;
    world.runtime.give_whole_server(&["c".to_owned()].into());
    let given = world.number(large).await;

    assert_eq!(refused, Err(Error::Overloaded(Limit::PluginMemory)));
    assert_eq!(given, Ok(5 * PAGES_PER_MIB));
}

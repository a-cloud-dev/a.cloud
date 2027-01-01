use std::{sync::Arc, time::Duration};

use crate::{
    fixtures,
    world::{World, budget, call, caller},
};
use acloud_runtime::*;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

const WAIT: Duration = Duration::from_secs(20);

async fn chain(limits: Limits) -> Arc<World> {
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
    world
}

fn start(world: &Arc<World>, request: Call) -> JoinHandle<Result<u32>> {
    let world = world.clone();
    tokio::spawn(async move { world.number(request).await })
}

async fn eventually(check: impl Fn() -> bool) {
    tokio::time::timeout(WAIT, async {
        while !check() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

fn single() -> Limits {
    Limits {
        max_concurrent_calls: 1,
        max_concurrent_per_plugin: 1,
        max_concurrent_per_tenant: 1,
        ..Limits::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nested_calls_under_full_limits_do_not_deadlock() {
    let world = chain(single()).await;

    let handles: Vec<_> = (0..24)
        .map(|x| start(&world, call("g", "a", "front", x)))
        .collect();

    for (x, handle) in (0u32..).zip(handles) {
        let result = tokio::time::timeout(WAIT, handle).await.unwrap().unwrap();
        assert_eq!(result, Ok(x + 3));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opposite_chains_fail_fast_instead_of_waiting_for_each_other() {
    let limits = Limits {
        max_concurrent_per_plugin: 1,
        ..Limits::default()
    };
    let world = World::new(limits).await;
    let a = fixtures::relay("front", &["back"]);
    let b = fixtures::plus("back", 1);
    let c = fixtures::relay("back", &["front"]);
    let d = fixtures::plus("front", 1);
    world
        .prepare("one", &[("x", &a), ("y", &b)], &[("x", "back", "y")])
        .await
        .unwrap();
    world
        .prepare("two", &[("y", &c), ("x", &d)], &[("y", "front", "x")])
        .await
        .unwrap();
    let first = world.authorizer.hold_consumer("x");
    let one = start(&world, call("one", "x", "front", 0));
    first.reached.acquire().await.unwrap().forget();

    let two = world.number(call("two", "y", "back", 0)).await;
    first.release.add_permits(1);
    let one = tokio::time::timeout(WAIT, one).await.unwrap().unwrap();

    assert_eq!(two, Err(Error::Overloaded(Limit::Plugin)));
    assert_eq!(one, Ok(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn overload_is_typed_and_the_queue_is_bounded() {
    let limits = Limits {
        max_queued_calls: 1,
        ..single()
    };
    let world = chain(limits).await;
    let hold = world.authorizer.hold_consumer("a");
    let running = start(&world, call("g", "a", "front", 0));
    hold.reached.acquire().await.unwrap().forget();
    let waiting = start(&world, call("g", "a", "front", 1));
    eventually(|| world.runtime.stats().queued_calls == 1).await;

    let rejected = world.number(call("g", "a", "front", 2)).await;
    hold.release.add_permits(2);

    assert_eq!(rejected, Err(Error::Overloaded(Limit::Queue)));
    assert_eq!(running.await.unwrap(), Ok(3));
    assert_eq!(waiting.await.unwrap(), Ok(4));
}

#[tokio::test(flavor = "multi_thread")]
async fn limits_apply_per_tenant_and_per_plugin() {
    for (limits, limit) in [
        (
            Limits {
                max_concurrent_per_tenant: 1,
                max_queued_calls: 0,
                ..Limits::default()
            },
            Limit::Tenant,
        ),
        (
            Limits {
                max_concurrent_per_plugin: 1,
                max_queued_calls: 0,
                ..Limits::default()
            },
            Limit::Plugin,
        ),
    ] {
        let world = chain(limits).await;
        let hold = world.authorizer.hold_consumer("a");
        let running = start(&world, call("g", "a", "front", 0));
        hold.reached.acquire().await.unwrap().forget();

        let second = world.number(call("g", "a", "front", 1)).await;
        let mut other = call("g", "c", "back", 1);
        other.caller = Caller {
            tenant: TenantId::new("other"),
            ..caller("bob")
        };
        let unrelated = world.number(other).await;
        hold.release.add_permits(1);

        assert_eq!(second, Err(Error::Overloaded(limit)));
        assert_eq!(unrelated, Ok(2));
        assert_eq!(running.await.unwrap(), Ok(3));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_app_gets_in_while_the_first_stands_at_its_limit() {
    let limits = Limits {
        max_concurrent_calls: 4,
        max_places_per_plugin: 2,
        max_queued_calls: 4,
        max_queued_per_plugin: 2,
        ..Limits::default()
    };
    let world = chain(limits).await;
    let hold = world.authorizer.hold_consumer("a");
    let greedy: Vec<_> = (0..4)
        .map(|x| start(&world, call("g", "a", "front", x)))
        .collect();
    eventually(|| world.runtime.stats().queued_calls == 2).await;
    assert_eq!(world.runtime.stats().running_calls, 2);

    let one_more = world.number(call("g", "a", "front", 4)).await;
    let other = world.number(call("g", "c", "back", 1)).await;
    hold.release.add_permits(greedy.len());

    assert_eq!(one_more, Err(Error::Overloaded(Limit::Queue)));
    assert_eq!(other, Ok(2));
    for (x, call) in (0u32..).zip(greedy) {
        assert_eq!(call.await.unwrap(), Ok(x + 3));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_with_a_server_of_its_own_may_fill_it_and_no_longer_when_it_is_taken_away() {
    let limits = Limits {
        max_concurrent_calls: 4,
        max_concurrent_per_plugin: 4,
        max_places_per_plugin: 2,
        ..Limits::default()
    };
    let world = chain(limits).await;
    let hold = world.authorizer.hold_consumer("a");
    let calls: Vec<_> = (0..4)
        .map(|x| start(&world, call("g", "a", "front", x)))
        .collect();
    eventually(|| world.runtime.stats().queued_calls == 2).await;

    world.runtime.give_whole_server(&["a".to_owned()].into());

    eventually(|| world.runtime.stats().running_calls == 4).await;
    world.runtime.give_whole_server(&[].into());
    hold.release.add_permits(calls.len());
    for (x, call) in (0u32..).zip(calls) {
        assert_eq!(call.await.unwrap(), Ok(x + 3));
    }
    let again: Vec<_> = (0..4)
        .map(|x| start(&world, call("g", "a", "front", x)))
        .collect();
    eventually(|| world.runtime.stats().queued_calls == 2).await;
    hold.release.add_permits(again.len());
    for call in again {
        assert!(call.await.unwrap().is_ok());
    }
}

fn assert_two_cancellations(world: &World) {
    let hops = world.audit.records();
    assert_eq!(hops.len(), 2);
    assert!(hops.iter().all(|r| r.outcome == Err(Error::Cancelled)));
    let entries = world.audit.entries();
    let cancelled = |r: &&EntryRecord| r.outcome == Err(Error::Cancelled);
    assert_eq!(entries.iter().filter(cancelled).count(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_the_outer_call_stops_nested_work_and_releases_it() {
    let limits = Limits {
        max_fuel: u64::MAX,
        ..single()
    };
    let world = World::new(limits).await;
    let a = fixtures::relay("front", &["back"]);
    let b = fixtures::spin("back");
    let c = fixtures::plus("back", 1);
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    world.prepare("h", &[("c", &c)], &[]).await.unwrap();
    let endless = Budget {
        fuel: u64::MAX,
        ..budget()
    };
    for dropped in [false, true] {
        let cancel = CancellationToken::new();
        let task = tokio::spawn({
            let (world, cancel) = (world.clone(), cancel.clone());
            async move {
                world
                    .runtime
                    .invoke(call("g", "a", "front", 0), endless, cancel)
                    .await
            }
        });
        eventually(|| world.runtime.stats().live_stores == 2).await;

        if dropped {
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
        } else {
            cancel.cancel();
            assert_eq!(task.await.unwrap(), Err(Error::Cancelled));
        }

        eventually(|| world.runtime.stats().live_stores == 0).await;
        assert_eq!(world.runtime.stats().running_calls, 0);
        assert_eq!(world.number(call("h", "c", "back", 1)).await, Ok(2));
    }
    assert_two_cancellations(&world);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revocation_while_queued_stops_the_call_before_any_guest_code() {
    let world = chain(single()).await;
    let hold = world.authorizer.hold_consumer("a");
    let running = start(&world, call("g", "a", "front", 0));
    hold.reached.acquire().await.unwrap().forget();
    let waiting = start(&world, call("g", "b", "middle", 1));
    eventually(|| world.runtime.stats().queued_calls == 1).await;
    assert_eq!(world.authorizer.entries().len(), 1);

    world.authorizer.revoke("b");
    hold.release.add_permits(1);

    assert_eq!(running.await.unwrap(), Ok(3));
    let denied = Error::Denied("plugin revoked".into());
    assert_eq!(waiting.await.unwrap(), Err(denied.clone()));
    let hops = world.authorizer.seen();
    assert_eq!(
        hops.iter()
            .filter(|hop| hop.consumer.as_str() == "b")
            .count(),
        1
    );
    let entry = world.audit.entries().pop().unwrap();
    assert_eq!(entry.outcome, Err(denied));
    assert_eq!(entry.fuel_used, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_ends_in_the_queue_is_recorded_without_being_authorized() {
    let world = chain(single()).await;
    let hold = world.authorizer.hold_consumer("a");
    let running = start(&world, call("g", "a", "front", 0));
    hold.reached.acquire().await.unwrap().forget();
    let short = Budget {
        timeout: Duration::from_millis(50),
        ..budget()
    };

    let late = world
        .runtime
        .invoke(call("g", "a", "front", 1), short, CancellationToken::new())
        .await;
    hold.release.add_permits(1);

    assert_eq!(late, Err(Error::Deadline));
    assert_eq!(running.await.unwrap(), Ok(3));
    assert_eq!(world.authorizer.entries().len(), 1);
    let outcomes: Vec<_> = world
        .audit
        .entries()
        .into_iter()
        .map(|r| r.outcome)
        .collect();
    assert_eq!(outcomes, [Err(Error::Deadline), Ok(())]);
}

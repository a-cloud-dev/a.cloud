use crate::{
    fixtures::{self, interface},
    world::{World, call, caller, digest},
};
use acloud_runtime::*;

async fn pair(calls: &[&str]) -> std::sync::Arc<World> {
    let world = World::default().await;
    let a = fixtures::relay("front", calls);
    let b = fixtures::plus("back", 1);
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_never_runs_without_a_hop_authorization() {
    let world = pair(&["back"]).await;
    world.authorizer.deny_user(Identity::User("ada".into()));

    let result = world.number(call("g", "a", "front", 1)).await;

    assert_eq!(result, Err(Error::Denied("user is not permitted".into())));
    let records = world.audit.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].provider, None);
    assert_eq!(records[0].fuel_used, 0);
    assert_eq!(records[0].outcome, result.map(|_| ()));
}

#[tokio::test(flavor = "multi_thread")]
async fn revocation_between_two_hops_stops_the_second() {
    let world = pair(&["back", "back"]).await;
    assert_eq!(world.number(call("g", "a", "front", 1)).await, Ok(4));
    world.authorizer.allow_only(1);

    let result = world.number(call("g", "a", "front", 1)).await;

    assert_eq!(result, Err(Error::Denied("grant revoked".into())));
    let records = world.audit.records();
    assert!(records[2].outcome.is_ok() && records[2].fuel_used > 0);
    assert_eq!(
        records[3].outcome,
        Err(Error::Denied("grant revoked".into()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_allowed_and_denied_calls_stay_apart() {
    let world = pair(&["back"]).await;
    world.authorizer.deny_user(Identity::User("eve".into()));

    let handles: Vec<_> = (0..16u32)
        .map(|x| {
            let world = world.clone();
            tokio::spawn(async move {
                let mut request = call("g", "a", "front", x);
                request.caller = caller(if x % 2 == 0 { "ada" } else { "eve" });
                (x, world.number(request).await)
            })
        })
        .collect();

    for handle in handles {
        let (x, result) = handle.await.unwrap();
        if x % 2 == 0 {
            assert_eq!(result, Ok(x + 2));
        } else {
            assert!(matches!(result, Err(Error::Denied(_))), "{result:?}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_authorizer_cannot_redirect_a_hop_outside_the_generation() {
    let world = pair(&["back"]).await;
    let other = fixtures::plus("back", 2);
    for provider in [
        Provider {
            plugin: PluginId::new("z"),
            digest: digest("z", &other),
            export: interface("back"),
        },
        Provider {
            plugin: PluginId::new("b"),
            digest: digest("b", &other),
            export: interface("back"),
        },
    ] {
        world
            .authorizer
            .override_binding("g", "a", "back", provider);

        let result = world.number(call("g", "a", "front", 1)).await;

        assert!(matches!(result, Err(Error::Incompatible(_))), "{result:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn unbound_and_cyclic_imports_never_count_as_prepared() {
    let world = World::default().await;
    let a = fixtures::relay("front", &["back"]);
    let b = fixtures::relay("back", &["front"]);

    let unbound = world.prepare("g", &[("a", &a)], &[]).await;
    let cycle = world
        .prepare(
            "g",
            &[("a", &a), ("b", &b)],
            &[("a", "back", "b"), ("b", "front", "a")],
        )
        .await;

    assert!(
        matches!(unbound, Err(Error::Incompatible(_))),
        "{unbound:?}"
    );
    assert!(matches!(cycle, Err(Error::Incompatible(_))), "{cycle:?}");
    assert_eq!(world.runtime.stats().loaded_workloads, 0);
    let missing = world.number(call("g", "a", "front", 1)).await;
    assert!(matches!(missing, Err(Error::Unavailable(_))), "{missing:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn every_entry_call_is_authorized_and_recorded() {
    let world = pair(&["back"]).await;

    let reply = world.run(call("g", "a", "front", 1)).await.unwrap();

    let entries = world.authorizer.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].caller, caller("ada"));
    assert_eq!(entries[0].generation, GenerationId::new("g"));
    assert_eq!(entries[0].plugin, PluginId::new("a"));
    assert!(entries[0].digest.as_str().starts_with("a-"));
    assert_eq!(entries[0].interface, interface("front"));
    assert_eq!(entries[0].function, "run");
    let records = world.audit.entries();
    assert_eq!(records[0].request, entries[0]);
    assert_eq!(records[0].outcome, Ok(()));
    assert_eq!(records[0].fuel_used, reply.fuel_used);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_plugin_cannot_be_entered() {
    let world = pair(&["back"]).await;
    world.authorizer.revoke("a");

    let result = world.number(call("g", "a", "front", 1)).await;

    let denied = Error::Denied("plugin revoked".into());
    assert_eq!(result, Err(denied.clone()));
    assert!(world.authorizer.seen().is_empty());
    let records = world.audit.entries();
    assert_eq!(records[0].outcome, Err(denied));
    assert_eq!(records[0].fuel_used, 0);
}

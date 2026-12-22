use crate::{
    fixtures::{self, interface},
    world::{World, call, caller},
};
use acloud_runtime::*;

#[tokio::test(flavor = "multi_thread")]
async fn three_level_chain_reaches_an_interface_the_runtime_never_heard_of() {
    let world = World::default().await;
    let a = fixtures::relay("front", &["middle"]);
    let b = fixtures::relay("middle", &["back"]);
    let c = fixtures::plus("back", 100);
    let prepared = world
        .prepare(
            "g",
            &[("a", &a), ("b", &b), ("c", &c)],
            &[("a", "middle", "b"), ("b", "back", "c")],
        )
        .await
        .unwrap();

    assert_eq!(world.number(call("g", "a", "front", 1)).await, Ok(103));

    let first = &prepared[0].shape;
    assert_eq!(first.imports[0].name, interface("middle"));
    assert_eq!(
        first.imports[0].function_names().collect::<Vec<_>>(),
        ["run"]
    );
    assert!(first.export(&interface("front")).is_some());

    let records = world.audit.records();
    assert_eq!(records.len(), 2);
    let inner = &records[0].request;
    assert_eq!(inner.consumer.as_str(), "b");
    assert_eq!(
        inner.chain.iter().map(PluginId::as_str).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(inner.caller, caller("ada"));
    assert!(records.iter().all(|record| record.outcome.is_ok()));
}

#[tokio::test(flavor = "multi_thread")]
async fn diamond_calls_the_shared_provider_through_both_sides() {
    let world = World::default().await;
    let a = fixtures::relay("top", &["left", "right"]);
    let b = fixtures::relay("left", &["bottom"]);
    let c = fixtures::relay("right", &["bottom"]);
    let d = fixtures::plus("bottom", 10);
    world
        .prepare(
            "g",
            &[("a", &a), ("b", &b), ("c", &c), ("d", &d)],
            &[
                ("a", "left", "b"),
                ("a", "right", "c"),
                ("b", "bottom", "d"),
                ("c", "bottom", "d"),
            ],
        )
        .await
        .unwrap();

    assert_eq!(world.number(call("g", "a", "top", 0)).await, Ok(23));
    assert_eq!(world.audit.records().len(), 4);
    assert_eq!(world.runtime.stats().compilations, 4);
    assert_eq!(world.runtime.stats().live_stores, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_users_share_no_guest_state() {
    let world = World::default().await;
    let a = fixtures::relay("front", &["tally"]);
    let b = fixtures::counter("tally");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "tally", "b")])
        .await
        .unwrap();

    let calls = (0..12u32).map(|x| {
        let world = world.clone();
        let user = if x % 2 == 0 { "ada" } else { "bob" };
        tokio::spawn(async move {
            let mut request = call("g", "a", "front", x);
            request.caller = caller(user);
            (x, world.number(request).await)
        })
    });
    for handle in calls.collect::<Vec<_>>() {
        let (x, result) = handle.await.unwrap();
        assert_eq!(result, Ok(1_000_000 + x + 1));
    }
    let seen = world.authorizer.seen();
    for name in ["ada", "bob"] {
        let identity = Identity::User(name.into());
        assert_eq!(
            seen.iter()
                .filter(|hop| hop.caller.identity == identity)
                .count(),
            6
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn guest_values_cannot_change_the_invocation_context() {
    let world = World::default().await;
    let a = fixtures::text_relay("front", "back");
    let b = fixtures::echo("back");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();
    let forged = "tenant=other;identity=admin;chain=root;generation=evil";

    let mut request = call("g", "a", "front", 0);
    request.args = vec![Val::String(forged.into())];
    let reply = world.run(request).await.unwrap();

    assert_eq!(reply.results, [Val::String(forged.into())]);
    let hop = &world.authorizer.seen()[0];
    assert_eq!(hop.caller, caller("ada"));
    assert_eq!(hop.generation, GenerationId::new("g"));
    assert_eq!(hop.chain, [PluginId::new("a")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn components_cannot_import_the_runtime_internal_interface() {
    let world = World::default().await;
    let bytes = fixtures::component(
        r#"(component (import "acloud:broker/anchor@1.0.0"
             (instance (export "run" (func)))))"#,
    );

    let refused = world.prepare("g", &[("a", &bytes)], &[]).await;

    assert!(
        matches!(refused, Err(Error::Incompatible(_))),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_gets_wasi_without_any_ambient_environment() {
    let world = World::default().await;
    let a = fixtures::relay("front", &["back"]);
    let b = fixtures::environment_count("back");
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await
        .unwrap();

    assert_eq!(world.number(call("g", "a", "front", 7)).await, Ok(8));
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_type_interfaces_need_no_provider() {
    let world = World::default().await;
    let a = fixtures::typed_consumer();
    let b = fixtures::typed_provider();
    world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "shapes", "b")])
        .await
        .unwrap();

    assert_eq!(world.number(call("g", "a", "front", 21)).await, Ok(42));
}

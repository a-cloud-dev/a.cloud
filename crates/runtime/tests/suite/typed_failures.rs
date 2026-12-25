use acloud_runtime::*;

use crate::{
    fixtures::{self, interface},
    world::{World, artifact, call},
};

const FIELD: &str = "
    interface field {
      variant error { denied, not-found, invalid(string), conflict(string), limit(string),
        unavailable }
      ask: func(x: u32) -> result<u32, error>;
    }
    interface front { run: func(x: u32) -> u32; }";
const FAILED: u32 = 1000;
const DENIED: u32 = FAILED;
const UNAVAILABLE: u32 = FAILED + 5;
const TRAPS_AT: u32 = 13;

fn package(world: &str) -> String {
    format!(
        "package root:fixture; package zz:unheard@1.0.0 {{ {FIELD} }} world fixture {{ {world} }}"
    )
}

fn consumer(asks: usize) -> Vec<u8> {
    let (imported, exported) = (interface("field"), interface("front"));
    let ask = format!(
        "local.get $x i32.const 16 call $ask
         i32.const 16 i32.load8_u
         if (result i32) i32.const 20 i32.load8_u i32.const {FAILED} i32.add
         else i32.const 20 i32.load end"
    );
    let earlier = format!("{ask} drop ").repeat(asks - 1);
    fixtures::build(
        &package(&format!("import {imported}; export {exported};")),
        &format!(
            r#"(module (import "{imported}" "ask" (func $ask (param i32 i32)))
                 {}
                 (func (export "{exported}#run") (param $x i32) (result i32) {earlier} {ask}))"#,
            fixtures::ALLOCATOR
        ),
    )
}

fn provider() -> Vec<u8> {
    let exported = interface("field");
    fixtures::build(
        &package(&format!("export {exported};")),
        &format!(
            r#"(module (memory (export "memory") 1)
                 (func (export "{exported}#ask") (param $x i32) (result i32)
                   local.get $x i32.const {TRAPS_AT} i32.eq if unreachable end
                   i32.const 16 i32.const 0 i32.store
                   i32.const 20 local.get $x i32.store
                   i32.const 16))"#
        ),
    )
}

async fn connected(asks: usize) -> std::sync::Arc<World> {
    let world = World::default().await;
    world
        .prepare(
            "g",
            &[("a", &consumer(asks)), ("b", &provider())],
            &[("a", "field", "b")],
        )
        .await
        .unwrap();
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_that_answers_is_passed_on() {
    let world = connected(1).await;

    assert_eq!(world.number(call("g", "a", "front", 7)).await, Ok(7));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_provider_is_told_as_unavailable() {
    let world = World::default().await;
    world
        .runtime
        .prepare(GenerationSpec {
            id: GenerationId::new("g"),
            artifacts: vec![artifact("a", &consumer(1))],
            edges: Vec::new(),
            unbound: vec![(PluginId::new("a"), interface("field"))],
            optional: Vec::new(),
            kept: Vec::new(),
        })
        .await
        .unwrap();

    assert_eq!(
        world.number(call("g", "a", "front", 7)).await,
        Ok(UNAVAILABLE)
    );
    assert!(world.audit.records()[0].outcome.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_call_is_told_as_denied() {
    let world = connected(1).await;
    world.authorizer.allow_only(0);

    assert_eq!(world.number(call("g", "a", "front", 7)).await, Ok(DENIED));
    assert_eq!(
        world.audit.records()[0].outcome,
        Err(Error::Denied("grant revoked".into()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_provider_does_not_take_its_caller_down() {
    let world = connected(2).await;

    let answer = world.number(call("g", "a", "front", TRAPS_AT)).await;

    assert_eq!(answer, Ok(UNAVAILABLE));
    assert_eq!(world.audit.records().len(), 2);
    assert!(
        world
            .audit
            .records()
            .iter()
            .all(|record| matches!(record.outcome, Err(Error::Trap(_))))
    );
    assert_eq!(world.runtime.stats().live_stores, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_budget_of_the_request_still_ends_it() {
    let world = World::new(Limits {
        max_hops: 1,
        ..Limits::default()
    })
    .await;
    world
        .prepare(
            "g",
            &[("a", &consumer(2)), ("b", &provider())],
            &[("a", "field", "b")],
        )
        .await
        .unwrap();

    assert_eq!(
        world.number(call("g", "a", "front", 7)).await,
        Err(Error::Budget(Resource::Hops))
    );
}

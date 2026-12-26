use std::sync::Arc;

use acloud_runtime::*;
use async_trait::async_trait;

use crate::{
    fixtures::{self, ALLOCATOR, interface},
    world::{TestAudit, TestAuthorizer, artifact, budget, call, digest},
};

const SQL: &str = "acloud:platform/sql@1.0.0";
const DECLARED: &str = "interface sql {
    variant error { denied, not-found, invalid(string), conflict(string), limit(string), unavailable }
    query: func() -> result<_, error>; }";

pub struct Instant(pub Vec<PlatformInterface>);

struct Answer;

#[async_trait]
impl PlatformSession for Answer {
    async fn call(&mut self, _: PlatformRequest<'_>) -> Result<Option<Val>, Fault> {
        Ok(None)
    }
}

#[async_trait]
impl PlatformProvider for Instant {
    fn interfaces(&self) -> &[PlatformInterface] {
        &self.0
    }

    async fn authorize(&self, _: &Invocation, _: &str) -> Result<(), Fault> {
        Ok(())
    }

    fn session(&self, _: &Invocation) -> Box<dyn PlatformSession> {
        Box::new(Answer)
    }
}

fn talker() -> Vec<u8> {
    let exported = interface("back");
    let wit = format!(
        "package root:fixture; package acloud:platform@1.0.0 {{ {DECLARED} }}
         package zz:unheard@1.0.0 {{ interface back {{ run: func(x: u32) -> u32; }} }}
         world fixture {{ import {SQL}; export {exported}; }}"
    );
    let core = format!(
        r#"(module
             (import "{SQL}" "query" (func $query (param i32)))
             {ALLOCATOR}
             (func (export "{exported}#run") (param $x i32) (result i32)
               (local $left i32) local.get $x local.set $left
               (block $done (loop $again
                 local.get $left i32.eqz br_if $done
                 i32.const 16 call $query
                 local.get $left i32.const 1 i32.sub local.set $left
                 br $again))
               local.get $x))"#
    );
    fixtures::build(&wit, &core)
}

async fn run(limits: Limits, hops: usize, queries: u32) -> acloud_runtime::Result<u32> {
    let authorizer = Arc::new(TestAuthorizer::default());
    let platform = Instant(
        PlatformInterface::parse(&format!("package acloud:platform@1.0.0; {DECLARED}")).unwrap(),
    );
    let runtime = Runtime::start_with_platform(
        limits,
        authorizer.clone(),
        Arc::new(TestAudit::default()),
        Arc::new(platform),
    )
    .await
    .unwrap();
    let (front, back) = (fixtures::relay("front", &vec!["back"; hops]), talker());
    let provider = Provider {
        plugin: PluginId::new("b"),
        digest: digest("b", &back),
        export: interface("back"),
    };
    authorizer.override_binding("g", "a", "back", provider);
    let edge = Edge {
        consumer: PluginId::new("a"),
        interface: interface("back"),
        provider: PluginId::new("b"),
        export: interface("back"),
    };
    let spec = GenerationSpec {
        id: GenerationId::new("g"),
        artifacts: vec![artifact("a", &front), artifact("b", &back)],
        edges: vec![edge],
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: Vec::new(),
    };
    runtime.prepare(spec).await.unwrap();
    let request = call("g", "a", "front", queries);
    let reply = runtime
        .invoke(request, budget(), Default::default())
        .await?;
    match reply.results.as_slice() {
        [Val::U32(value)] => Ok(*value),
        other => panic!("unexpected results {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hundreds_of_platform_calls_need_no_plugin_hops() {
    let limits = Limits {
        max_hops: 1,
        ..Limits::default()
    };

    assert_eq!(run(limits, 1, 600).await, Ok(601));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_platform_budget_is_one_per_chain_and_named_in_the_error() {
    let limits = Limits {
        max_platform_calls: 5,
        ..Limits::default()
    };

    let within = run(limits.clone(), 1, 5).await;
    let across_hops = run(limits, 3, 2).await;

    assert!(within.is_ok(), "{within:?}");
    let exhausted = Error::Budget(Resource::PlatformCalls);
    assert_eq!(across_hops, Err(exhausted.clone()));
    assert_eq!(
        exhausted.to_string(),
        "budget exhausted: calls to the platform"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_platform_budget_buys_no_plugin_hop() {
    let limits = Limits {
        max_hops: 2,
        max_platform_calls: u32::MAX,
        ..Limits::default()
    };

    let result = run(limits, 3, 1).await;

    let exhausted = Error::Budget(Resource::Hops);
    assert_eq!(result, Err(exhausted.clone()));
    assert_eq!(
        exhausted.to_string(),
        "budget exhausted: calls to other plugins"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_platform_budget_ends_a_runaway_plugin() {
    let result = run(Limits::default(), 1, 20_000).await;

    assert_eq!(result, Err(Error::Budget(Resource::PlatformCalls)));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "benchmark"]
async fn platform_call_benchmark() {
    const CALLS: u32 = 10_000;
    let limits = Limits::default();
    let empty = std::time::Instant::now();
    run(limits.clone(), 1, 0).await.unwrap();
    let empty = empty.elapsed();
    let full = std::time::Instant::now();
    run(limits, 1, CALLS).await.unwrap();
    let per_call = full.elapsed().saturating_sub(empty) / CALLS;
    println!("broker cost of one platform call: {per_call:?}");
}

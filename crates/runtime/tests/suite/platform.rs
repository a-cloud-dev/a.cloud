use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use std::time::Duration;

use acloud_runtime::*;
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::{
    fixtures::{self, ALLOCATOR, interface},
    world::{TestAudit, TestAuthorizer, artifact, budget, call, digest},
};

const SQL: &str = "acloud:platform/sql@1.0.0";

fn declared(functions: &str) -> String {
    format!(
        "interface sql {{
           variant error {{ denied, not-found, invalid(string), conflict(string), limit(string), unavailable }}
           {functions} }}"
    )
}

const OFFERED: &str = "begin: func() -> result<_, error>; commit: func() -> result<_, error>;";

#[derive(Default)]
struct Counters {
    opened: AtomicUsize,
    denied: AtomicBool,
    closed: AtomicUsize,
    dropped: AtomicUsize,
}

struct Provided {
    interfaces: Vec<PlatformInterface>,
    counters: Arc<Counters>,
}

struct Session {
    open: bool,
    counters: Arc<Counters>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.counters.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl PlatformSession for Session {
    async fn call(&mut self, request: PlatformRequest<'_>) -> Result<Option<Val>, Fault> {
        self.open = request.function == "begin";
        Ok(None)
    }

    fn holds_transaction(&self) -> bool {
        self.open
    }

    async fn close(&mut self) {
        self.counters.closed.fetch_add(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl PlatformProvider for Provided {
    fn interfaces(&self) -> &[PlatformInterface] {
        &self.interfaces
    }

    async fn authorize(&self, _: &Invocation, _: &str) -> Result<(), Fault> {
        if self.counters.denied.load(Ordering::SeqCst) {
            return Err(Fault::new(FaultKind::Denied, ""));
        }
        Ok(())
    }

    fn session(&self, _: &Invocation) -> Box<dyn PlatformSession> {
        self.counters.opened.fetch_add(1, Ordering::SeqCst);
        Box::new(Session {
            open: false,
            counters: self.counters.clone(),
        })
    }
}

fn guest(functions: &str) -> Vec<u8> {
    let (front, back) = (interface("front"), interface("back"));
    let wit = format!(
        "package root:fixture; package acloud:platform@1.0.0 {{ {} }} package zz:unheard@1.0.0 {{
           interface front {{ run: func(x: u32) -> u32; }}
           interface back {{ run: func(x: u32) -> u32; }} }}
         world fixture {{ import {SQL}; import {back}; export {front}; }}",
        declared(functions)
    );
    let core = format!(
        r#"(module
             (import "{SQL}" "begin" (func $begin (param i32)))
             (import "{SQL}" "commit" (func $commit (param i32)))
             (import "{back}" "run" (func $hop (param i32) (result i32)))
             {ALLOCATOR}
             (func (export "{front}#run") (param $x i32) (result i32)
               i32.const 16 call $begin
               local.get $x i32.const 1 i32.eq if i32.const 0 call $hop drop end
               local.get $x i32.const 2 i32.eq if unreachable end
               local.get $x i32.const 3 i32.eq if (loop $again br $again) end
               local.get $x i32.const 4 i32.eq
               if i32.const 16 call $commit i32.const 0 call $hop drop end
               i32.const 16 i32.load8_u i32.const 10 i32.mul
               i32.const 20 i32.load8_u i32.add))"#
    );
    fixtures::build(&wit, &core)
}

struct Harness {
    runtime: Runtime,
    audit: Arc<TestAudit>,
    counters: Arc<Counters>,
}

async fn harness(limits: Limits) -> Harness {
    let authorizer = Arc::new(TestAuthorizer::default());
    let audit = Arc::new(TestAudit::default());
    let counters = Arc::new(Counters::default());
    let platform = Arc::new(Provided {
        interfaces: PlatformInterface::parse(&format!(
            "package acloud:platform@1.0.0; {}",
            declared(OFFERED)
        ))
        .unwrap(),
        counters: counters.clone(),
    });
    let runtime = Runtime::start_with_platform(limits, authorizer.clone(), audit.clone(), platform)
        .await
        .unwrap();
    let (front, back) = (guest(OFFERED), fixtures::plus("back", 1));
    authorizer.override_binding(
        "g",
        "a",
        "back",
        Provider {
            plugin: PluginId::new("b"),
            digest: digest("b", &back),
            export: interface("back"),
        },
    );
    runtime
        .prepare(GenerationSpec {
            id: GenerationId::new("g"),
            artifacts: vec![artifact("a", &front), artifact("b", &back)],
            edges: vec![Edge {
                consumer: PluginId::new("a"),
                interface: interface("back"),
                provider: PluginId::new("b"),
                export: interface("back"),
            }],
            unbound: Vec::new(),
            optional: Vec::new(),
            kept: Vec::new(),
        })
        .await
        .unwrap();
    Harness {
        runtime,
        audit,
        counters,
    }
}

impl Harness {
    async fn run(&self, x: u32, timeout: Duration) -> Result<Val> {
        let budget = Budget {
            timeout,
            ..budget()
        };
        let reply = self
            .runtime
            .invoke(call("g", "a", "front", x), budget, CancellationToken::new())
            .await?;
        Ok(reply.results[0].clone())
    }

    fn dropped(&self) -> usize {
        self.counters.dropped.load(Ordering::SeqCst)
    }
}

const LONG: Duration = Duration::from_secs(20);

#[tokio::test(flavor = "multi_thread")]
async fn no_other_plugin_is_called_while_a_transaction_is_open() {
    let harness = harness(Limits::default()).await;

    let open = harness.run(1, LONG).await;
    let committed = harness.run(4, LONG).await;

    assert_eq!(open, Err(Error::TransactionOpen));
    assert_eq!(committed, Ok(Val::U32(0)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_ends_with_its_invocation_however_it_ends() {
    let harness = harness(Limits::default()).await;

    assert_eq!(harness.run(0, LONG).await, Ok(Val::U32(0)));
    assert_eq!(harness.counters.closed.load(Ordering::SeqCst), 1);
    assert!(matches!(harness.run(2, LONG).await, Err(Error::Trap(_))));
    let spun = harness.run(3, Duration::from_millis(300)).await;
    assert!(
        matches!(spun, Err(Error::Deadline | Error::Budget(_))),
        "{spun:?}"
    );
    let opened = || harness.counters.opened.load(Ordering::SeqCst);
    let before = opened();
    let token = CancellationToken::new();
    let cancel = token.clone();
    let request = harness
        .runtime
        .invoke(call("g", "a", "front", 3), budget(), token);
    let (outcome, ()) = tokio::join!(request, async move {
        while opened() == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        cancel.cancel();
    });
    assert!(outcome.is_err());

    assert_eq!(harness.dropped(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_grant_is_a_typed_answer_on_the_next_call() {
    let harness = harness(Limits::default()).await;
    assert_eq!(harness.run(0, LONG).await, Ok(Val::U32(0)));
    harness.counters.denied.store(true, Ordering::SeqCst);

    let refused = harness.run(0, LONG).await;

    assert_eq!(refused, Ok(Val::U32(10)));
    assert_eq!(harness.dropped(), 1);
    let last = harness.audit.records().pop().unwrap();
    assert_eq!(last.outcome, Err(Error::Refused(FaultKind::Denied)));
    assert_eq!(last.provider, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn platform_calls_have_their_own_budget_and_spend_fuel() {
    let platform = harness(Limits {
        max_platform_calls: 1,
        ..Limits::default()
    })
    .await;
    let hops = harness(Limits {
        max_hops: 0,
        ..Limits::default()
    })
    .await;
    let fuel = harness(Limits {
        platform_call_fuel: u64::MAX,
        ..Limits::default()
    })
    .await;

    let exhausted = Err(Error::Budget(Resource::PlatformCalls));
    assert_eq!(platform.run(4, LONG).await, exhausted);
    assert_eq!(hops.run(0, LONG).await, Ok(Val::U32(0)));
    assert_eq!(hops.run(4, LONG).await, Err(Error::Budget(Resource::Hops)));
    assert_eq!(fuel.run(0, LONG).await, Err(Error::Budget(Resource::Fuel)));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_must_match_what_the_platform_offers() {
    let harness = harness(Limits::default()).await;
    let changed = guest("begin: func() -> result<u32, error>; commit: func() -> result<_, error>;");

    let outcome = harness
        .runtime
        .prepare(GenerationSpec {
            id: GenerationId::new("h"),
            artifacts: vec![artifact("c", &changed)],
            edges: Vec::new(),
            unbound: Vec::new(),
            optional: Vec::new(),
            kept: Vec::new(),
        })
        .await;

    let Err(Error::NeedsUpdate { plugin, reason }) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(plugin, "c");
    assert!(reason.contains("sql@1.0.0#begin"), "{reason}");
}

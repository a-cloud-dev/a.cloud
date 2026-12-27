use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use acloud_runtime::*;
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::{
    fixtures::{self, ALLOCATOR, interface},
    world::{TestAudit, TestAuthorizer, artifact, budget, call},
};

const LIMIT: usize = 96;
const OTHER_WAY: u32 = 1000;
const OVER_THE_LIMIT: u32 = 104;
const SQL: &str = "acloud:platform/sql@1.0.0";
const DECLARED: &str = "interface sql {
    variant error { denied, not-found, invalid(string), conflict(string), limit(string), unavailable }
    put: func(name: string, data: list<u8>) -> result<_, error>;
    signed: func(name: string, data: list<s8>) -> result<_, error>;
}";

#[derive(Default)]
struct Provided {
    interfaces: Vec<PlatformInterface>,
    denied: Arc<AtomicBool>,
}

struct Session;

#[async_trait]
impl PlatformSession for Session {
    async fn call(&mut self, _: PlatformRequest<'_>) -> Result<Option<Val>, Fault> {
        Ok(None)
    }
}

#[async_trait]
impl PlatformProvider for Provided {
    fn interfaces(&self) -> &[PlatformInterface] {
        &self.interfaces
    }

    async fn authorize(&self, _: &Invocation, _: &str) -> Result<(), Fault> {
        if self.denied.load(Ordering::SeqCst) {
            return Err(Fault::new(FaultKind::Denied, ""));
        }
        Ok(())
    }

    fn session(&self, _: &Invocation) -> Box<dyn PlatformSession> {
        Box::new(Session)
    }
}

fn caller() -> Vec<u8> {
    let front = interface("front");
    let wit = format!(
        "package root:fixture; package acloud:platform@1.0.0 {{ {DECLARED} }}
         package zz:unheard@1.0.0 {{ interface front {{ run: func(x: u32) -> u32; }} }}
         world fixture {{ import {SQL}; export {front}; }}"
    );
    let core = format!(
        r#"(module
             (import "{SQL}" "put" (func $put (param i32 i32 i32 i32 i32)))
             (import "{SQL}" "signed" (func $signed (param i32 i32 i32 i32 i32)))
             {ALLOCATOR}
             (func (export "{front}#run") (param $x i32) (result i32)
               local.get $x i32.const {OTHER_WAY} i32.ge_u
               if
                 i32.const 0 i32.const 0 i32.const 4096
                 local.get $x i32.const {OTHER_WAY} i32.sub i32.const 16 call $signed
               else
                 i32.const 0 i32.const 0 i32.const 4096 local.get $x i32.const 16 call $put
               end
               i32.const 16 i32.load8_u
               if (result i32) i32.const 100 i32.const 20 i32.load8_u i32.add
               else i32.const 0 end))"#
    );
    fixtures::build(&wit, &core)
}

async fn runtime(denied: Arc<AtomicBool>) -> Runtime {
    let interfaces =
        PlatformInterface::parse(&format!("package acloud:platform@1.0.0; {DECLARED}")).unwrap();
    let platform = Arc::new(Provided { interfaces, denied });
    let limits = Limits {
        max_value_bytes: LIMIT,
        ..Limits::default()
    };
    let runtime = Runtime::start_with_platform(
        limits,
        Arc::new(TestAuthorizer::default()),
        Arc::new(TestAudit::default()),
        platform,
    )
    .await
    .unwrap();
    runtime
        .prepare(GenerationSpec {
            id: GenerationId::new("g"),
            artifacts: vec![artifact("a", &caller())],
            edges: Vec::new(),
            unbound: Vec::new(),
            optional: Vec::new(),
            kept: Vec::new(),
        })
        .await
        .unwrap();
    runtime
}

async fn run(runtime: &Runtime, x: u32) -> Result<Val> {
    let reply = runtime
        .invoke(
            call("g", "a", "front", x),
            budget(),
            CancellationToken::new(),
        )
        .await?;
    Ok(reply.results[0].clone())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_size_is_refused_at_the_same_byte_as_a_block_and_value_by_value() {
    let runtime = runtime(Arc::default()).await;
    let mut answers = Vec::new();

    for length in 0..u32::try_from(LIMIT).unwrap() {
        let block = run(&runtime, length).await;
        let values = run(&runtime, OTHER_WAY + length).await;
        assert_eq!(block, values, "{length} bytes");
        answers.push(block);
    }

    assert_eq!(answers.first(), Some(&Ok(Val::U32(0))));
    assert_eq!(answers.last(), Some(&Ok(Val::U32(OVER_THE_LIMIT))));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_right_is_the_same_answer_as_a_block_and_value_by_value() {
    let denied = Arc::new(AtomicBool::new(true));
    let runtime = runtime(denied).await;

    for length in [4, u32::try_from(LIMIT).unwrap()] {
        let block = run(&runtime, length).await;
        let values = run(&runtime, OTHER_WAY + length).await;

        assert_eq!(block, Ok(Val::U32(100)), "{length} bytes");
        assert_eq!(values, block, "{length} bytes");
    }
}

use std::{
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

use acloud_runtime::*;
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::{
    fixtures::{self, interface},
    world::{artifact, budget, call, digest},
};

const COLD_ROUNDS: usize = 10;
const LATENCY_CALLS: usize = 3000;
const LOAD_WINDOW: Duration = Duration::from_secs(5);
const MEMORY_BATCHES: usize = 6;
const MEMORY_BATCH_CALLS: usize = 10_000;
const FILLER_FUNCTIONS: usize = 4000;

struct Fixed(Provider);

#[async_trait]
impl Authorizer for Fixed {
    async fn authorize_entry(&self, _entry: &EntryRequest) -> Result<(), Denial> {
        Ok(())
    }

    async fn authorize(&self, _hop: &HopRequest) -> Result<Provider, Denial> {
        Ok(self.0.clone())
    }
}

struct Silent;

impl AuditSink for Silent {
    fn record(&self, _hop: HopRecord) {}

    fn record_entry(&self, _entry: EntryRecord) {}
}

fn filled() -> Vec<u8> {
    let filler: String = (0..FILLER_FUNCTIONS)
        .map(|i| {
            format!(
                "(func $f{i} (param i32) (result i32) local.get 0 i32.const {i} i32.mul
                   local.get 0 i32.xor i32.const 7 i32.rotl)"
            )
        })
        .collect();
    fixtures::leaf("back", &filler, "local.get $x")
}

fn limits() -> Limits {
    Limits {
        max_concurrent_per_tenant: 32,
        ..Limits::default()
    }
}

async fn start(back: &[u8]) -> Runtime {
    let provider = Provider {
        plugin: PluginId::new("b"),
        digest: digest("b", back),
        export: interface("back"),
    };
    Runtime::start(limits(), Arc::new(Fixed(provider)), Arc::new(Silent))
        .await
        .unwrap()
}

async fn prepare(runtime: &Runtime, front: &[u8], back: &[u8]) {
    let spec = GenerationSpec {
        id: GenerationId::new("g"),
        artifacts: vec![artifact("a", front), artifact("b", back)],
        edges: vec![Edge {
            consumer: PluginId::new("a"),
            interface: interface("back"),
            provider: PluginId::new("b"),
            export: interface("back"),
        }],
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: Vec::new(),
    };
    runtime.prepare(spec).await.unwrap();
}

async fn once(runtime: &Runtime, request: Call) {
    runtime
        .invoke(request, budget(), CancellationToken::new())
        .await
        .unwrap();
}

fn report(name: &str, mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    let at = |percent: usize| samples[(samples.len() - 1) * percent / 100];
    println!(
        "{name}: n={} min={:?} p50={:?} p99={:?} max={:?}",
        samples.len(),
        at(0),
        at(50),
        at(99),
        at(100)
    );
    at(50)
}

fn shell(program: &str, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn resident_kib() -> u64 {
    let pid = std::process::id().to_string();
    shell("ps", &["-o", "rss=", "-p", &pid]).parse().unwrap()
}

async fn cold(name: &str, front: &[u8], back: &[u8]) {
    let mut samples = Vec::new();
    for _ in 0..COLD_ROUNDS {
        let runtime = start(back).await;
        let begun = Instant::now();
        prepare(&runtime, front, back).await;
        samples.push(begun.elapsed());
        runtime.shutdown().await.unwrap();
    }
    println!("{name} component bytes: {} + {}", front.len(), back.len());
    report(name, samples);
}

async fn latency(runtime: &Runtime, name: &str, request: Call) -> Duration {
    let mut samples = Vec::new();
    for _ in 0..LATENCY_CALLS {
        let begun = Instant::now();
        once(runtime, request.clone()).await;
        samples.push(begun.elapsed());
    }
    report(name, samples)
}

async fn throughput(runtime: &Arc<Runtime>, parallel: usize) {
    let begun = Instant::now();
    let tasks: Vec<_> = (0..parallel)
        .map(|_| {
            let runtime = runtime.clone();
            tokio::spawn(async move {
                let mut calls = 0u64;
                while begun.elapsed() < LOAD_WINDOW {
                    once(&runtime, call("g", "a", "front", 1)).await;
                    calls += 1;
                }
                calls
            })
        })
        .collect();
    let mut total = 0;
    for task in tasks {
        total += task.await.unwrap();
    }
    let rate = total as f64 / begun.elapsed().as_secs_f64();
    println!("one-hop calls at {parallel} parallel: {total} calls, {rate:.0}/s");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "benchmark: run in release with --ignored --nocapture"]
async fn benchmark() {
    println!("load before: {}", shell("uptime", &[]));
    let front = fixtures::relay("front", &["back"]);
    let back = fixtures::plus("back", 1);
    cold("cold prepare, tiny", &front, &back).await;
    cold("cold prepare, filled", &front, &filled()).await;

    let runtime = Arc::new(start(&back).await);
    prepare(&runtime, &front, &back).await;
    let direct = latency(&runtime, "warm call, no hop", call("g", "b", "back", 1)).await;
    let hopped = latency(&runtime, "warm call, one hop", call("g", "a", "front", 1)).await;
    println!(
        "one-hop overhead at p50: {:?}",
        hopped.saturating_sub(direct)
    );
    for parallel in [1, 8, 32] {
        throughput(&runtime, parallel).await;
    }
    println!("resident before growth run: {} KiB", resident_kib());
    for batch in 1..=MEMORY_BATCHES {
        for _ in 0..MEMORY_BATCH_CALLS {
            once(&runtime, call("g", "a", "front", 1)).await;
        }
        let calls = batch * MEMORY_BATCH_CALLS;
        println!("resident after {calls} calls: {} KiB", resident_kib());
    }
    println!("live stores after: {}", runtime.stats().live_stores);
    println!("load after: {}", shell("uptime", &[]));
}

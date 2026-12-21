# Platform 2.0: initial runtime observations

Measured 2026-12-21 at existing core `39e8470ef2b3f79aaa1e471e61672993a0e40ba5`, Rust 1.99.0, Wasmtime 51.0.2 (existing lockfile), Linux x86_64 on an AMD EPYC 7763 cloud worker. These are small local development measurements taken while other builds ran, not deployment estimates or acceptance of the CRUD performance budget.

## Existing legacy runtime

Single caller, five fresh benchmark-process runs. Build profile dev, opt-level 1, no debug info or incremental compilation. Each row has 2,000 untimed warm-ups and 20,000 timed calls **per run**. All three native controls and the Wasm case see the same synthetic `{"value":"ping"}` payload. The legacy host compiles/warms the instance template before measurement, creates each call's store and instance, serializes JSON and deserializes the response. No storage, host bridge, auth, HTTP or SQL is in this benchmark.

Numbers are the range of the five per-run percentile values (not a pooled percentile).

| Work | p50 | p95 | p99 |
|---|---:|---:|---:|
| Timer floor | 30 ns | 31 ns | 31 ns |
| Native JSON value clone | 100–150 ns | 111–171 ns | 130–301 ns |
| Native JSON serialize + parse | 301–311 ns | 321–591 ns | 341–2,344 ns |
| Legacy warm host, fresh store and instance | 8.00–11.09 µs | 11.58–42.60 µs | 42.07–125.58 µs |

A separate embedded smoke at `9e2d2e8b89ff35544998fe963b42e0b71377cea9` ran on the same worker. The unstripped debug binaries were 801,364,504 bytes (native runner), 3,604,079 bytes (provider guest), and 11,157,270 bytes (consumer guest). Three entire cold-process smoke runs took 5.72, 6.02 and 6.09 seconds; peak child RSS was 138,600 KiB. This includes host startup, compilation, two workloads including denial, loopback HTTP calls and shutdown. It is not a request latency comparison or a release artifact size.

## Reproduce the legacy measurement

Use a disposable checkout of the exact revision with native suite sources materialized using `python3 scripts/suite_plugins.py`. Temporarily save the following as `crates/plugins/examples/legacy_baseline.rs`. Build and run with:

```sh
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_INCREMENTAL=0 \
  cargo +1.99.0 run --locked -p acloud-plugins --example legacy_baseline
```

Record CPU/container limits and repeat the resulting binary from five fresh processes. Delete only the temporary example (not a repository feature). Full comparison still requires the same authenticated Postgres-backed workload on Laravel/native, legacy, bounded embedded, component link and remote verified-provider paths, with concurrency, deadline, memory, throughput, cold cache and release size measured separately.

```rust
use acloud_plugins::{DEFAULT_FUEL, WasmHost};
use serde_json::Value;
use std::{hint::black_box, time::Instant};

fn sample<T>(name: &str, mut call: impl FnMut() -> T) {
    const N: usize = 20_000;
    for _ in 0..2_000 { black_box(call()); }
    let mut samples = Vec::with_capacity(N);
    for _ in 0..N {
        let t = Instant::now();
        black_box(call());
        samples.push(t.elapsed().as_nanos());
    }
    samples.sort_unstable();
    println!("{name}: n={N} p50={}ns p95={}ns p99={}ns", samples[9999], samples[18999], samples[19799]);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let host = WasmHost::new(Some(dir.path()))?;
    let wasm = wat::parse_str(r#"(module
      (memory (export "memory") 1)
      (global $bump (mut i32) (i32.const 1024))
      (func (export "acloud_alloc") (param $n i32) (result i32) (local $p i32)
        (local.set $p (global.get $bump))
        (global.set $bump (i32.add (local.get $p) (local.get $n)))
        (local.get $p))
      (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
        (i64.or (i64.shl (i64.extend_i32_u (local.get 2)) (i64.const 32))
                (i64.extend_i32_u (local.get 3)))))"#)?;
    let payload = serde_json::json!({"value":"ping"});
    host.warm("baseline", "baseline-fixture", &wasm)?;
    assert_eq!(host.call_action("baseline", "baseline-fixture", &wasm, "echo", &payload, DEFAULT_FUEL)?,payload);
    sample("timer-floor", || black_box(()));
    sample("native-value-clone", || black_box(&payload).clone());
    sample("native-json-roundtrip", || serde_json::from_slice::<Value>(&serde_json::to_vec(black_box(&payload)).unwrap()).unwrap());
    sample("legacy-warm-fresh-store-and-instance", || host.call_action("baseline", "baseline-fixture", &wasm, "echo", black_box(&payload), DEFAULT_FUEL).unwrap());
    Ok(())
}
```

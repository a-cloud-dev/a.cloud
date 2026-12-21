# Platform 2.0 performance baseline protocol

Current verified baseline revision: `39e8470ef2b3f79aaa1e471e61672993a0e40ba5`. The current legacy host uses fuel, an AOT cache, bounded memory and optional pooling in [wasm.rs](../../crates/plugins/src/wasm.rs); these are code observations, not measurements. No comparative run has been recorded yet.

Use one synthetic SQL-backed Projects issue-summary fixture with the same owner, membership check, data and response bytes. Test equivalent native call, legacy host ABI, embedded WIT call, same-process component-to-component call, native provider and authenticated loopback remote provider. Track layer-level time as well as end-to-end HTTP so guest overhead isn't hidden by unrelated UI or database setup. Keep failures visible separately, never filter timeouts out of latency results.

| Run | Setup | Record |
|---|---|---|
| Cold host / first call | Fresh process and empty artifact cache per sample; fixed guest bytes | Startup, compile, first response, peak and idle RSS |
| Warm steady state | Warm data and artifact cache; same CPU/memory constraints and fixture | Throughput, p50/p95/p99, CPU, RSS at concurrency 1, 8, 32 |
| Streaming | Same deterministic payload and network MTU, compare local and remote | Bytes/s, p95 completion, memory and backpressure |
| Limits | Repeat with same bounded concurrency and timeouts | Deadline/cleanup behavior and queue depth; no work after cancellation |
| Packaging | Compare release builds with identical optimization and feature selection | ELF size, container size, cold startup impact |

Record exact commits, compiler, host OS/CPU, VM limits, PostgreSQL version, configuration, sample counts and raw observations. Run cold at least 10 times and warm at least 5 fixed-duration runs per mode. Initial target: less than 10% added representative CRUD end-to-end latency over today's supported path, with errors and resource usage no worse at comparable throughput. This is a gate, not a promised result.

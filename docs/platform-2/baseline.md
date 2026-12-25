# Platform 2.0 performance baseline protocol

Baseline revision: `39e8470ef2b3f79aaa1e471e61672993a0e40ba5`. No comparative run has been recorded yet. The JSON host is removed; its reference measurement is in [platform-2-runtime-baseline.md](../test-reports/platform-2-runtime-baseline.md).

Use one synthetic SQL-backed Projects issue-summary fixture with the same owner, membership check, data and response bytes. Test equivalent native call, the JSON host, embedded WIT call, component-to-component call through the broker, native provider behind the broker and authenticated loopback remote provider. Track layer-level time as well as end-to-end HTTP so guest overhead isn't hidden by unrelated UI or database setup. Keep failures visible separately, never filter timeouts out of latency results.

| Run | Setup | Record |
|---|---|---|
| Cold host / first call | Fresh process and empty artifact cache per sample; fixed guest bytes | Startup, compile, first response, peak and idle RSS |
| Warm steady state | Warm data and artifact cache; same CPU/memory constraints and fixture | Throughput, p50/p95/p99, CPU, RSS at concurrency 1, 8, 32 |
| Streaming | Same deterministic payload and network MTU, compare local and remote | Bytes/s, p95 completion, memory and backpressure |
| Limits | Repeat with same bounded concurrency and timeouts | Deadline/cleanup behavior and queue depth; no work after cancellation |
| Packaging | Compare release builds with identical optimization and feature selection | ELF size, container size, cold startup impact |

Record exact commits, compiler, host OS/CPU, VM limits, PostgreSQL version, configuration, sample counts and raw observations. Run cold at least 10 times and warm at least 5 fixed-duration runs per mode. Initial target: less than 10% added representative CRUD end-to-end latency over the JSON host's measurement, with errors and resource usage no worse at comparable throughput. This is a gate, not a promised result.

## Long folder in Files

For the performance run, not now. Measured on 2026-12-25 with 1200 files in one folder, one Mac under a load of 20 to 29, debug server, the page scrolling itself to its end:

| | Chromium | Firefox |
|---|---|---|
| Server, one page of 200 files | 72 to 108 ms | 64 to 93 ms |
| From the first page to all 1200 rows | 1.8 s | 5.8 s |
| Longest frame at 400, 800 and 1200 rows | 194, 232, 323 ms | 546, 659, 1701 ms |

The server is not the cost: every page of 200 draws longer than the one before, because all rows stay in the document. Drawing only the rows in view is the place to fix it.

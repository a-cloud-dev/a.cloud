# Opt-in Laravel Projects authorization seam

Standalone experiment only. No listener, production route, suite pin change, or default application enablement. The temporary Laravel app injects the narrow Projects service, instance settings, zone policy and plugin-grant repository. The route takes its actor from Laravel's `Authenticated` extractor; `acting_as` provides fixture identities tied to real PostgreSQL users. The test uses an explicit fixed ingress zone, never a request-supplied zone/header. Real Projects SQL resolves the authorized issue and rechecks membership. The adapter checks the current app flag, both Projects and caller-plugin zone policy, plugin activation and current local capability approval on each call.

## Reproduce in a disposable core checkout

The business WIT belongs to the Projects plugin. The Core experiment keeps only the consumer world and its test-only exports. Materialize the exact merged Projects source and the canonical WIT from that source without editing `plugins/native.lock`, the workspace manifest or root Cargo lock. From a disposable checkout of this a.cloud branch:

```sh
plugins_dir="$(mktemp -d)"
plugins_rev=03be5f514e0cab99a5c59805eb07d12e5d0da5e1
git -C "$plugins_dir" init -q
git -C "$plugins_dir" fetch -q --depth=1 --no-tags https://github.com/a-cloud-dev/plugins.git "$plugins_rev"
git -C "$plugins_dir" checkout -q --detach FETCH_HEAD
test "$(git -C "$plugins_dir" rev-parse HEAD)" = "$plugins_rev"
python3 scripts/suite_plugins.py --source "$plugins_dir"
./experiments/laravel-projects-read/materialize-contract.sh "$plugins_dir"
git diff --exit-code -- plugins/native.lock Cargo.toml Cargo.lock

# Set DATABASE_URL to disposable PostgreSQL; the harness creates test databases.
cargo test --locked --manifest-path experiments/laravel-projects-read/Cargo.toml --test authorized_read
./experiments/laravel-projects-read/smoke-wasm.sh
```

Use Rust 1.99 with the `wasm32-wasip2` target. Both versions ran locally against disposable PostgreSQL 17.12: the direct native route passed one test (4.35 s), and the combined Laravel/Wasm/Projects route passed the same test (10.36 s). These are elapsed test times including fixture setup and live database checks, not latency benchmarks. The local verification used an isolated core-only build overlay containing the same merged Projects read source; the commands above keep that override out of the committed production workspace.

Run `./smoke-wasm.sh` (with the `wasm32-wasip2` Rust target installed) to opt into the same authorization sequence through a real Wasm consumer. That route uses the pinned embedded wasmCloud library (started by the Laravel fixture’s boot hook) and `NullServer`, with one fresh store per call and a scoped authority lease. The same loaded workload and compiled guest are reused across approval revocation, project-membership revocation and disabling the application. Neither account, zone nor plugin identity is a WIT parameter. The handler now awaits the typed WIT export directly; there is no internal HTTP dispatch task or listener. The guest imports only a typed issue-summary contract from a trusted native host callback whose narrow services recheck authorization against PostgreSQL.

The fixture does not exercise production cookie login, proxy forwarding, pooled stores, signed-package admission or actual tenant isolation. Database statement cancellation is not proved by dropping Rust futures. A default-off production candidate should construct its opaque context in the real Laravel auth and resolved-zone layer and invoke the adapter without passing user or zone identity through any guest argument. Production enabling requires a separate review, the remaining resource gates below and a verified authorization policy for installed artifacts.

## Bounded typed invocation

The opt-in Laravel fixture invokes the consumer's WIT export directly. It
creates one fresh wash store per call, sets finite fuel before instantiating
the consumer, and applies an epoch callback driven by the caller's deadline
and explicit cancellation. No internal HTTP dispatch task can outlive the
awaited invocation. The PostgreSQL-backed fixture checks actual out-of-fuel
and interrupt traps after the native read, caller cleanup, and a fresh
successful read.

Wash's stock aggregate guest memory limiter remains installed. This
fixture tests a 4 MiB pooled ceiling per linear memory and a 6 MiB
aggregate guest budget across two fresh stores using the same Projects
consumer. It checks refusal at each limit, that each store's memory size is
independent, and that dropping a store returns its charge. Neither setting
is a whole-store total memory cap or a process RSS limit. The native callback
also has an async timeout and cancel wake. Those drop the local operation
future, but the test does not prove that PostgreSQL has stopped an already
dispatched statement. There are no linked guest providers in this fixture;
the bound is not yet demonstrated during wash's linked-provider startup.

## Matched warm read timings (opt-in)

After materializing the same suite source and building the exact guest with
`smoke-wasm.sh`, run the existing authorized-read test with captured output
disabled:

```sh
export PROJECTS_CANARY_COMPONENT=/absolute/path/to/acloud-laravel-projects-guest.wasm
PROJECTS_CANARY_BENCH=1 cargo test --locked --features wasm-canary \
  --test authorized_read -- --nocapture
```

The timing mode shares the disposable PostgreSQL database, issue, viewer, RPC
contract, and bounded Wasm invocation with the authorization test. It runs
12 warm-up pairs then 100 timed requests for each backend, serialized, with
alternating backend order. Each response must be HTTP 200 with exactly the same
JSON; the assertion happens after timing. Nearest-rank p50, p95 and p99 cover the
in-process Laravel test request, native IAM/database read, and response
production; the Wasm case includes the typed bridge and a fresh bounded store.
They exclude database provisioning, guest compilation, network listening, and
the real deployment login flow. This is a local matched microbenchmark, not a
production or concurrent-load measurement.

Initial local run on bounded canary `e549761d` (Rust 1.99.0, unoptimized
test and Wasm dev profiles with debug info disabled, PostgreSQL 17.12 loopback
with 16 MB shared buffers, Linux 6.18.64 x86_64, AMD EPYC 7763 and nine visible
logical CPUs):

| Backend | Samples | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: |
| Native | 100 | 6.904 ms | 18.416 ms | 23.862 ms |
| Bounded embedded WIT | 100 | 10.586 ms | 35.330 ms | 48.550 ms |

The aggregate median difference was 3.682 ms in this one run. These figures
do not establish production latency, scalability, guest-language overhead, or
release-build parity.

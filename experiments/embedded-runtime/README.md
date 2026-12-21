# Embedded Projects component canary

This opt-in experiment does not join the application Cargo workspace or change its production runtime. It loads a Projects WIT provider and an independent consumer as two WebAssembly components into one embedded wasmCloud 2.14.0 workload. The fixture provider returns a synthetic title, not a row from the production Projects database.

Use Rust 1.99.0 and install the WASI target with `rustup +1.99.0 target add wasm32-wasip2`. From this directory run `./smoke.sh`. The process starts the host in-process with one ephemeral loopback listener and no external orchestrator, pulls no OCI workloads, checks refusal of a consumer with an unresolved import, verifies the provider's title and a missing project, and shuts the host down. The listener is only the test trigger: Laravel remains the application's production ingress.

The fixture uses no external host plugins or guest-facing environment/volume grants, sets empty network allowlists, configures warm concurrency and declares memory requirements. The per-component memory declaration is not treated as proof of memory isolation. It does not assert that every production egress path is denied, measure a hard per-invocation fuel budget (the upstream CPU field is not an enforced in-process quota) or prove multitenant isolation. It is not a replacement for the existing plugin host, nor an authenticated Projects migration. To adopt a later production adapter: prove policy gates and deadlines at every supported trigger, bind trusted user/tenant context and permissions, measure parity, and wire it explicitly into Laravel's lifecycle.

Upstream reference: [wasmCloud v2.14.0's local inter-component call test](https://github.com/wasmCloud/wasmCloud/blob/v2.14.0/crates/wash-runtime/tests/integration_inter_component_call.rs).

## Native callback canary, without a listener

Run `./smoke-native.sh` for the separate typed host-callback smoke. The same compiled consumer fixture is called with four overlapping host-owned scopes: approved account, wrong account, approval missing, and no caller context. Only the approved account can read the synthetic `issue-summary`; requests do not pass an account or approval argument to the WIT import. The test also cancels a registered store scope and checks cleanup, and confirms that an authorized missing issue is distinct from denial.

The host binds a Rust `HostPlugin`, receives the resolved workload, and builds a fresh store through public wasmCloud APIs for each invocation. Its scoped lease binds the caller to the runtime-generated store, workload and component IDs together. The normal wasmCloud ingress does not carry a trusted per-request a.cloud user into `ActiveCtx`. This experiment calls the explicit store path under `NullServer`; it does not start a loopback listener or use ambient request-global state.

A production candidate would be default-off and owned by Laravel's boot/shutdown lifecycle. Its authenticated handler would authorize one narrowly scoped read and construct an opaque host-owned caller context after its existing middleware, then pass that into the adapter that owns the fresh store and its lease. It must not reuse a store under another account or let detached work inherit authorization. Production activation needs reviewer approval and tests for tenant membership, policy revocation, per-call resource limits and cancellation of already-dispatched work. The current cancellation check covers scope cleanup before dispatch, not interruption of already-running host work.

## Compiled type preflight and bounded guest store

Run `./smoke-types.sh` to compile the actual provider, consumer, and an independently rebuilt provider using the same interface name with a different parameter type. The check inspects Wasmtime's compiled component instance/function types, not manifest text, and rejects `u64` in place of `u32`. The real linker remains the final link check. This fixture verifies one specific contract; it is not a generic package admission API.

Run `cargo run --locked --bin resource-bounds` to check a small deterministic guest against an embedder-owned store from the wash engine. It proves that explicit fuel traps unfinished execution, a 128 KiB per-store guest linear memory cap prevents further growth, a fresh store starts at its own memory size, and explicit epoch cancellation or deadline interrupts an already executing guest without completing its callback. The nominal timing is scheduler-dependent, not a hard real-time SLA. This does not yet prove the stock workload or Laravel path uses those settings, nor cancellation of an already-dispatched native service call.

## Frozen generic host (opt-in)

Run `python3 smoke-frozen.py` with Rust 1.99 and `wasm32-wasip2`.
The driver builds only the host binary, starts it, then independently builds
and attaches two pairs of real Wasm components from test-only source. The binary
does not embed fixture business WIT, contract version names, generated business
bindings or component bytes. One host PID serves both workloads, and its binary
hash is checked before and after the additions.

Fixture metadata supplies provider/consumer IDs, exact versioned interface IDs
and artifact locations. Independent local operator commands grant a single
(provider, consumer, interface) tuple. The host checks real component type
names before handing the linkage to wasmCloud/Wasmtime, and rechecks the grant
before dispatch. Disable removes the runtime workload and its captured trigger.
The test grants a wrong-version tuple (which still cannot bind), exercises a
same-name but incompatible record shape, revokes one active workload without
revoking the other, and disables one while the other remains live.

This is a serialized acceptance fixture, not a package format or deployment
service. Manifest inputs and stdin control are local test-driver inputs, not
untrusted tenant inputs. It does not check signatures or bind package identity
to artifact bytes, share a provider across workloads, prove revocation of
calls already in progress, persist policy, or prove production resource limits.
Its internal WASI HTTP trigger delegates all egress/lifecycle behavior to
`NullServer`; it does not listen on a socket. The competing production design
should use verified packages plus persisted tenant/install authorization and
business contracts maintained separately by their plugins, not these fixture
manifests or business test doubles.

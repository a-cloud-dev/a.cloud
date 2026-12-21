# Embedded Projects component canary

This opt-in experiment does not join the application Cargo workspace or change its production runtime. It loads a Projects WIT provider and an independent consumer as two WebAssembly components into one embedded wasmCloud 2.14.0 workload. The fixture provider returns a synthetic title, not a row from the production Projects database.

Use Rust 1.99.0 and install the WASI target with `rustup +1.99.0 target add wasm32-wasip2`. From this directory run `./smoke.sh`. The process starts the host in-process with one ephemeral loopback listener and no external orchestrator, pulls no OCI workloads, checks refusal of a consumer with an unresolved import, verifies the provider's title and a missing project, and shuts the host down. The listener is only the test trigger: Laravel remains the application's production ingress.

The fixture uses no external host plugins or guest-facing environment/volume grants, sets empty network allowlists and configures memory and warm-concurrency limits. It does not assert that every production egress path is denied, measure a hard per-invocation fuel budget (the upstream CPU field is not an enforced in-process quota) or prove multitenant isolation. It is not a replacement for the existing plugin host, nor an authenticated Projects migration. To adopt a later production adapter: prove policy gates and deadlines at every supported trigger, bind trusted user/tenant context and permissions, measure parity, and wire it explicitly into Laravel's lifecycle.

Upstream reference: [wasmCloud v2.14.0's local inter-component call test](https://github.com/wasmCloud/wasmCloud/blob/v2.14.0/crates/wash-runtime/tests/integration_inter_component_call.rs).

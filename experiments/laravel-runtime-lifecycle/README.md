# Embedded component runtime lifecycle

Opt-in test workspace. Run with Rust 1.99:

```sh
cargo test --locked --manifest-path experiments/laravel-runtime-lifecycle/Cargo.toml
cargo tree --locked --manifest-path experiments/laravel-runtime-lifecycle/Cargo.toml -i wasmtime
```

This compiles the dormant server service source against a real Laravel 0.3.0
application. Its singleton owns one embedded wash-runtime 2.14.0 host.
Laravel's `booted` callback starts it before the serve future; after that
future returns (including a graceful drain or a serving error), the owner
awaits the host's shutdown. A late boot error also goes through cleanup.
Concurrent stop callers share a single runtime stop. Losing one waiter
after teardown starts does not cancel the spawned teardown task while the
Tokio process remains alive.

Laravel 0.3.0 does not expose a general asynchronous application shutdown
callback. Its `run_on_shutdown` is a periodic tick and is not used as the
runtime owner. The production integration point after cutover is the outer
`server/src/console/serve.rs::Serve::handle` lifecycle: register this service
for the server host and put the existing serve-and-gracefully-drain future
inside `ComponentRuntime::run`. Do not add a separate listener: the service
uses wasmCloud's no-listener `NullServer`. This experiment does not run the
production serve command, listen on any socket, or dispatch a plugin.

There is no production Cargo feature, dependency, configuration, route, or
default change. The test workspace contains wash-runtime's Wasmtime 48
family only, not the current production `acloud-plugins` Wasmtime 51
dependency. At cutover, update the normal dependency graph atomically:
link this ownership layer to a supported wash-runtime pin, remove the
legacy `acloud-plugins` runtime feature and JSON execution code (keeping
package/registry metadata owned by the application), and assert the resulting
normal server Cargo tree has only wash-runtime's Wasmtime family. Do not
ship two engines by enabling both Cargo paths.

This checkpoint proves lifecycle only. Admission, activation, trusted call
authority, workload quotas and end-to-end shutdown of executing guests belong
to the cutover acceptance test, alongside the production serve command. The
activation layer must stop admitting work, drain or cancel its own invocations,
and stop its active workloads before releasing the host; this fixture starts
no workloads and does not establish those guarantees. Process termination and
external cancellation of the outer serve supervisor are not tested.

use super::{admission::allowed_standard_import, *};
use std::sync::atomic::AtomicUsize;

#[path = "../../tests/support/components.rs"]
mod components;

use components::Fixture;

const INTERFACE: &str = "vendor:catalog/inventory@2.3.1";

fn fixture(fixture: Fixture) -> Result<Bytes> {
    Ok(components::build(fixture)?.into())
}

fn request(path: &'static str) -> ComponentRequest {
    ComponentRequest {
        method: http::Method::GET,
        path: http::uri::PathAndQuery::from_static(path),
        body: Bytes::new(),
    }
}

async fn answer(
    runtime: &RuntimeHost,
    pair: &PreparedComponentBinding,
    path: &'static str,
) -> Result<ComponentResponse> {
    let (_alive, cancelled) = tokio::sync::oneshot::channel();
    runtime
        .invoke(pair, request(path), || async { Ok(()) }, cancelled)
        .await
}

async fn refusal(
    runtime: &RuntimeHost,
    pair: &PreparedComponentBinding,
    path: &'static str,
) -> Result<String> {
    let outcome = answer(runtime, pair, path).await;
    ensure!(runtime.trigger.targets.lock().unwrap().is_empty());
    Ok(format!("{:#}", outcome.err().context("call succeeded")?))
}

async fn linked() -> Result<(RuntimeHost, PreparedComponentBinding)> {
    let runtime = RuntimeHost::start().await?;
    let pair = runtime.prepare(
        fixture(Fixture::Provider)?,
        fixture(Fixture::Consumer)?,
        INTERFACE,
    )?;
    Ok((runtime, pair))
}

#[tokio::test]
async fn external_vendor_pair_is_dispatched_only_under_current_authority() -> Result<()> {
    let (runtime, pair) = linked().await?;
    let p = fixture(Fixture::Provider)?;
    let c = fixture(Fixture::Consumer)?;
    let wrong = fixture(Fixture::WrongShapeProvider)?;
    assert!(
        runtime
            .prepare(p, c.clone(), "vendor:catalog/inventory@2.3.0")
            .is_err()
    );
    assert!(runtime.prepare(wrong, c, INTERFACE).is_err());
    let calls = AtomicUsize::new(0);
    let (_alive, cancelled) = tokio::sync::oneshot::channel();
    let revoked = runtime
        .invoke(
            &pair,
            request("/lamp"),
            || async {
                ensure!(
                    calls.fetch_add(1, Ordering::SeqCst) == 0,
                    "approval revoked before dispatch"
                );
                Ok(())
            },
            cancelled,
        )
        .await;
    assert!(revoked.err().unwrap().to_string().contains("revoked"));
    assert!(runtime.trigger.targets.lock().unwrap().is_empty());
    let response = answer(&runtime, &pair, "/lamp").await?;
    assert_eq!(response.status, http::StatusCode::OK);
    assert_eq!(response.body, "lamp:1599");
    let missing = answer(&runtime, &pair, "/chair").await?;
    assert_eq!(missing.status, http::StatusCode::NOT_FOUND);
    runtime.host.clone().stop().await
}

#[tokio::test]
async fn guest_fuel_and_memory_are_bounded_and_not_shared_between_calls() -> Result<()> {
    let (runtime, pair) = linked().await?;
    let exhausted = refusal(&runtime, &pair, "/spin").await?;
    assert!(exhausted.contains("fuel"), "{exhausted}");
    assert_eq!(
        answer(&runtime, &pair, "/grow-small").await?.body,
        "granted"
    );
    assert_eq!(
        answer(&runtime, &pair, "/grow-large").await?.body,
        "refused"
    );
    for _ in 0..2 {
        assert_eq!(answer(&runtime, &pair, "/visits").await?.body, "1");
    }
    runtime.host.clone().stop().await
}

#[tokio::test]
async fn a_running_guest_is_stopped_by_cancellation_and_by_the_deadline() -> Result<()> {
    let (runtime, pair) = linked().await?;
    let (caller, cancelled) = tokio::sync::oneshot::channel::<()>();
    let started = std::time::Instant::now();
    let (dropped, ()) = tokio::join!(
        runtime.invoke(&pair, request("/sleep"), || async { Ok(()) }, cancelled),
        async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            drop(caller);
        }
    );
    assert!(dropped.err().unwrap().to_string().contains("cancelled"));
    assert!(started.elapsed() < CALL_TIMEOUT);
    assert!(runtime.trigger.targets.lock().unwrap().is_empty());
    let late = refusal(&runtime, &pair, "/sleep").await?;
    assert!(late.contains("deadline exceeded"), "{late}");
    assert_eq!(answer(&runtime, &pair, "/lamp").await?.body, "lamp:1599");
    runtime.host.clone().stop().await
}

#[test]
fn standard_imports_do_not_allow_ambient_egress() {
    assert!(allowed_standard_import("wasi:http/types@0.2.12"));
    assert!(!allowed_standard_import(
        "wasi:http/outgoing-handler@0.2.12"
    ));
    assert!(!allowed_standard_import("wasi:sockets/tcp@0.2.12"));
    assert!(!allowed_standard_import("wasi:config/store@0.2.0"));
    assert!(!allowed_standard_import("wasi:io/streams@0.3.0"));
}

use super::{admission::allowed_standard_import, *};
use std::sync::atomic::AtomicUsize;

fn fixture(name: &str) -> Bytes {
    std::fs::read(std::env::var_os(name).expect("run smoke-execute.sh to set fixture paths"))
        .expect("fixture cannot be read")
        .into()
}

fn request() -> ComponentRequest {
    ComponentRequest {
        method: http::Method::GET,
        path: "/lamp".parse().unwrap(),
        body: Bytes::new(),
    }
}

#[tokio::test]
#[ignore = "requires separately built vendor WASI components; run smoke-execute.sh"]
async fn external_vendor_pair_is_dispatched_only_under_current_authority() -> Result<()> {
    let runtime = RuntimeHost::start().await?;
    let p = fixture("VENDOR_PROVIDER");
    let c = fixture("VENDOR_CONSUMER");
    let wrong = fixture("VENDOR_WRONG_PROVIDER");
    let interface = "vendor:catalog/inventory@2.3.1";
    assert!(
        runtime
            .prepare(p.clone(), c.clone(), "vendor:catalog/inventory@2.3.0")
            .is_err()
    );
    assert!(runtime.prepare(wrong, c.clone(), interface).is_err());
    let pair = runtime.prepare(p, c, interface)?;
    let calls = AtomicUsize::new(0);
    let (_alive, cancelled) = tokio::sync::oneshot::channel();
    let revoked = runtime
        .invoke(
            &pair,
            request(),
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
    let (_alive, cancelled) = tokio::sync::oneshot::channel();
    let start = std::time::Instant::now();
    let response = runtime
        .invoke(&pair, request(), || async { Ok(()) }, cancelled)
        .await?;
    eprintln!(
        "synthetic per-call admission/load/invoke/unbind: {:?}",
        start.elapsed()
    );
    assert_eq!(response.status, http::StatusCode::OK);
    assert_eq!(response.body, "lamp:1599");
    let (drop_caller, cancelled) = tokio::sync::oneshot::channel();
    drop(drop_caller);
    let dropped = runtime
        .invoke(&pair, request(), || async { Ok(()) }, cancelled)
        .await;
    assert!(dropped.err().unwrap().to_string().contains("cancelled"));
    assert!(runtime.trigger.targets.lock().unwrap().is_empty());
    runtime.host.stop().await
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

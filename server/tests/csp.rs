#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::prelude::*;

const ASSETS: &str = "public/build/assets";

fn header(response: &laravel::testing::TestResponse, name: &str) -> String {
    response.header(name).unwrap_or_default().to_owned()
}

fn policy(response: &laravel::testing::TestResponse) -> String {
    header(response, "content-security-policy")
}

struct Probe(std::path::PathBuf);

impl Probe {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(ASSETS);
        std::fs::create_dir_all(&directory).expect("assets directory");
        let path = directory.join(name);
        std::fs::write(&path, bytes).expect("probe file");

        Self(path)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[laravel::test(app = support::app)]
async fn ordinary_pages_keep_the_strict_policy(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    for path in ["/files", "/account", "/login"] {
        let response = app.get(path).acting_as(&alice).await;
        let text = policy(&response);

        assert!(!text.contains("wasm-unsafe-eval"), "{path}: {text}");
        assert!(!text.contains("worker-src"), "{path}: {text}");
        assert!(text.contains("script-src 'nonce-") && text.contains("'strict-dynamic'"));
        assert!(!text.contains("'unsafe-eval'"), "{path}: {text}");
    }
}

#[laravel::test(app = support::app)]
async fn only_the_editor_page_may_run_webassembly_and_workers(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    let text = policy(&app.get("/office/12345").acting_as(&alice).await);

    assert!(
        text.contains("'strict-dynamic' 'wasm-unsafe-eval';"),
        "{text}"
    );
    assert!(text.contains("worker-src 'self';"), "{text}");
    assert!(!text.contains("'unsafe-eval'"), "{text}");
    let others = policy(&app.get("/office/12345/model").acting_as(&alice).await);
    assert!(!others.contains("wasm-unsafe-eval"), "{others}");
    let create = policy(&app.get("/officeX").acting_as(&alice).await);
    assert!(!create.contains("wasm-unsafe-eval"), "{create}");
}

#[laravel::test(app = support::app)]
async fn built_scripts_carry_the_worker_policy(app: Application) {
    let _script = Probe::new("csp-probe-worker.js", b"self.onmessage = () => {};");

    let response = app.get("/build/assets/csp-probe-worker.js").await;

    response.assert_ok();
    assert_eq!(
        policy(&response),
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'"
    );
    assert!(header(&response, "cache-control").contains("immutable"));
}

#[laravel::test(app = support::app)]
async fn webassembly_files_have_their_type_and_precompressed_variants(app: Application) {
    let module = b"\0asm\x01\0\0\0";
    let _plain = Probe::new("csp-probe.wasm", module);
    let _brotli = Probe::new("csp-probe.wasm.br", b"brotli bytes");
    let _gzip = Probe::new("csp-probe.wasm.gz", b"gzip bytes");

    let plain = app.get("/build/assets/csp-probe.wasm").await;
    plain
        .assert_ok()
        .assert_header("content-type", "application/wasm");
    assert!(header(&plain, "cache-control").contains("immutable"));
    let brotli = app
        .get("/build/assets/csp-probe.wasm")
        .header("accept-encoding", "br")
        .await;
    brotli.assert_ok().assert_header("content-encoding", "br");
    assert_eq!(header(&brotli, "content-type"), "application/wasm");
    let script = Probe::new("csp-probe-script.js", b"console.log(1);");
    let _script_gz = Probe::new("csp-probe-script.js.gz", b"gzip js");
    let served = app
        .get("/build/assets/csp-probe-script.js")
        .header("accept-encoding", "gzip, br;q=0.1")
        .await;
    served.assert_ok().assert_header("content-encoding", "gzip");
    assert_eq!(header(&served, "content-type"), "text/javascript");
    drop(script);
    let gzip = app
        .get("/build/assets/csp-probe.wasm")
        .header("accept-encoding", "gzip")
        .await;
    gzip.assert_ok().assert_header("content-encoding", "gzip");
}

#[laravel::test(app = support::app)]
async fn moving_between_the_editor_and_other_pages_is_a_full_page_load(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    let into = app
        .get("/office/7")
        .acting_as(&alice)
        .header("x-inertia", "true")
        .header("referer", "http://localhost/files")
        .await;
    into.assert_status(409)
        .assert_header("x-inertia-location", "/office/7");
    let out = app
        .get("/files?sort=name")
        .acting_as(&alice)
        .header("x-inertia", "true")
        .header("referer", "http://localhost/office/7?x=1")
        .await;
    out.assert_status(409)
        .assert_header("x-inertia-location", "/files?sort=name");
    let html = app
        .get("/files")
        .acting_as(&alice)
        .await
        .text()
        .replace("&quot;", "\"");
    let version = html
        .split("\"version\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the page version")
        .to_owned();
    let inside = app
        .get("/files")
        .acting_as(&alice)
        .header("x-inertia", "true")
        .header("x-inertia-version", &version)
        .header("referer", "http://localhost/account")
        .await;
    inside.assert_ok();
}

#[laravel::test(app = support::app)]
async fn entering_and_leaving_a_meeting_room_is_a_full_page_load(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    let into = app
        .get("/meet/abc-defg-hij")
        .acting_as(&alice)
        .header("x-inertia", "true")
        .header("referer", "http://localhost/meet")
        .await;
    into.assert_status(409)
        .assert_header("x-inertia-location", "/meet/abc-defg-hij");
    let out = app
        .get("/meet")
        .acting_as(&alice)
        .header("x-inertia", "true")
        .header("referer", "http://localhost/meet/abc-defg-hij")
        .await;
    out.assert_status(409)
        .assert_header("x-inertia-location", "/meet");
}

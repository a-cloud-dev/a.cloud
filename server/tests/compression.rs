#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::prelude::*;

const ASSETS: &str = "public/build/assets";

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
async fn pages_are_compressed_for_clients_that_accept_it(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/files")
        .acting_as(&alice)
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");
    app.get("/files")
        .acting_as(&alice)
        .header("accept-encoding", "br, gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "br");
}

#[laravel::test(app = support::app)]
async fn pages_stay_plain_without_accept_encoding(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/files")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_header_missing("content-encoding")
        .assert_see("<html");
}

#[laravel::test(app = support::app)]
async fn json_answers_are_compressed(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/ocs/v2.php/cloud/capabilities?format=json")
        .acting_as(&alice)
        .header("ocs-apirequest", "true")
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");
}

#[laravel::test(app = support::app)]
async fn precompressed_assets_are_not_compressed_twice(app: Application) {
    let name = "compression-probe.js";
    let _plain = Probe::new(name, &[b'a'; 4096]);
    let _brotli = Probe::new(&format!("{name}.br"), &[b'b'; 4096]);

    app.get(format!("/build/assets/{name}"))
        .header("accept-encoding", "br, gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "br");
}

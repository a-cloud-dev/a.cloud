use acloud_core::Cloud;
use acloud_plugins::sha256_hex;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::Shelf;
use crate::component_http::world::{World, package};

const PLUGIN: &str = "surface-probe";
const PAGE: &str = r#"{"name":"Surface probe","icon":"note","nav":[],"surfaces":{"editor":{"script":"editor.js"}}}"#;
const SCRIPT: &[u8] = b"export default () => undefined\n";
const ENGINE: &[u8] = b"\0asm\x01\0\0\0";

fn words() -> String {
    format!("[{}\"end\"]", "\"word\",".repeat(2000))
}

async fn installed() -> (World, Shelf, String) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let words = words();
    let built = package(
        PLUGIN,
        "0.1.0",
        Fixture::Tail,
        "[capabilities]\nscopes = [\"acloud:surface\"]\n",
        &[
            ("page/page.json", PAGE.as_bytes()),
            ("page/page.js", b"code"),
            ("assets/editor.js", SCRIPT),
            ("assets/engine/core.wasm", ENGINE),
            ("assets/engine/words.json", words.as_bytes()),
        ],
    );
    let digest = sha256_hex(&built);
    shelf.publish_packages(&[(format!("{PLUGIN}-0.1.0.acpkg"), built)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    let assets = world
        .app
        .resolve::<Cloud>()
        .await
        .plugins
        .component_page(PLUGIN, &digest)
        .await
        .expect("read the page")
        .and_then(|page| page.assets_digest)
        .expect("the digest of the assets");
    (world, shelf, assets)
}

async fn status(world: &World, path: &str) -> u16 {
    world.app.get(path).await.status().as_u16()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_surface_gets_a_sealed_document_and_only_the_assets_of_its_version() {
    let (world, _shelf, assets) = installed().await;
    let document = format!("/plugin-surface/{PLUGIN}/{assets}/editor");
    let base = format!("/plugin-assets/{PLUGIN}/{assets}/sealed");

    let shown = world.app.get(document.clone()).await;
    shown
        .assert_ok()
        .assert_header("x-content-type-options", "nosniff");
    let policy = shown.headers()["content-security-policy"]
        .to_str()
        .expect("a policy")
        .to_owned();
    assert!(
        policy.starts_with("sandbox allow-scripts allow-modals allow-forms; default-src 'none'"),
        "{policy}"
    );
    assert!(
        policy.contains(&format!("{base}/ 'wasm-unsafe-eval'")),
        "{policy}"
    );
    assert!(policy.contains("form-action 'none'"), "{policy}");
    assert!(!policy.contains("allow-same-origin"), "{policy}");
    assert!(shown.headers().get("set-cookie").is_none());
    assert!(shown.text().contains(&format!("{base}/editor.js")));

    let script = world.app.get(format!("{base}/editor.js")).await;
    script
        .assert_ok()
        .assert_header("access-control-allow-origin", "*")
        .assert_header("cache-control", "public, max-age=31536000, immutable")
        .assert_header("content-security-policy", "default-src 'none'; sandbox");
    assert!(
        script
            .text()
            .starts_with(";{for(const n of['RTCPeerConnection'")
    );
    assert!(script.text().ends_with("export default () => undefined\n"));
    large_files_are_compressed(&world, &base).await;

    let zeros = "0".repeat(64);
    for path in [
        format!("/plugin-surface/{PLUGIN}/{assets}/absent"),
        format!("/plugin-surface/{PLUGIN}/{zeros}/editor"),
        format!("/plugin-surface/other/{assets}/editor"),
        format!("/plugin-assets/other/{assets}/sealed/editor.js"),
        format!("/plugin-assets/{PLUGIN}/{zeros}/sealed/editor.js"),
        format!("/plugin-assets/{PLUGIN}/{assets}/open/editor.js"),
        format!("{base}/../page/page.js"),
    ] {
        assert_eq!(status(&world, &path).await, 404, "{path}");
    }

    let (code, body) = world
        .admin_send(
            "PUT",
            &format!("/admin/plugins/{PLUGIN}/component-desired"),
            json!({ "enabled": false }),
        )
        .await;
    assert_eq!(code, 302, "{body}");
    assert_eq!(status(&world, &document).await, 404);
    assert_eq!(status(&world, &format!("{base}/editor.js")).await, 404);
}

async fn large_files_are_compressed(world: &World, base: &str) {
    let engine = world.app.get(format!("{base}/engine/core.wasm")).await;
    engine
        .assert_ok()
        .assert_header("content-type", "application/wasm");

    let small = world
        .app
        .get(format!("{base}/engine/core.wasm"))
        .header("accept-encoding", "br")
        .await;
    assert!(small.headers().get("content-encoding").is_none());
    let large = world
        .app
        .get(format!("{base}/engine/words.json"))
        .header("accept-encoding", "gzip, br")
        .await;
    large
        .assert_ok()
        .assert_header("content-encoding", "br")
        .assert_header("vary", "accept-encoding")
        .assert_header("content-type", "application/json");
    let plain = world.app.get(format!("{base}/engine/words.json")).await;
    assert!(plain.headers().get("content-encoding").is_none());
    assert_eq!(plain.text(), words());
}

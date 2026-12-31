use std::path::PathBuf;

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;
use acloud_plugins::{build_acpkg, sha256_hex, sign_bytes, verify_component_package};
use ed25519_dalek::SigningKey;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_gallery::write_index;
use crate::component_http::store_world::{Shelf, confirming};
use crate::component_http::world::{World, package};

pub(super) const PLUGIN: &str = "surface-probe";
const PAGE: &str = r#"{"name":"Surface probe","icon":"note","nav":[],"surfaces":{"editor":{"script":"editor.js"}}}"#;
const SCRIPT: &[u8] = b"export default () => undefined\n";
const ENGINE: &[u8] = b"\0asm\x01\0\0\0";

fn words() -> String {
    format!("[{}\"end\"]", "\"word\",".repeat(2000))
}

fn words_of(version: &str) -> String {
    format!("[{}\"end\"]", format!("\"{version}\",").repeat(2000))
}

pub(super) fn code_of(version: &str) -> String {
    format!("export const page = '{version}'\n").repeat(200)
}

fn built(version: &str) -> Vec<u8> {
    built_with(version, "\"acloud:surface\", \"acloud:device-store\"")
}

pub(super) fn built_with(version: &str, scopes: &str) -> Vec<u8> {
    let words = words();
    package(
        PLUGIN,
        version,
        Fixture::Tail,
        &format!("[capabilities]\nscopes = [{scopes}]\n"),
        &[
            ("page/page.json", PAGE.as_bytes()),
            ("page/page.js", code_of(version).as_bytes()),
            ("assets/editor.js", SCRIPT),
            (
                "assets/later.js",
                format!("export default '{version}'\n").as_bytes(),
            ),
            ("assets/engine/core.wasm", ENGINE),
            ("assets/engine/words.json", words.as_bytes()),
            ("assets/engine/edition.json", words_of(version).as_bytes()),
        ],
    )
}

pub(super) struct Edition {
    bundle: String,
    pub(super) assets: String,
    pub(super) digest: String,
}

pub(super) async fn take(world: &World, shelf: &Shelf, version: &str) -> Edition {
    take_built(world, shelf, version, built(version)).await
}

pub(super) async fn take_built(
    world: &World,
    shelf: &Shelf,
    version: &str,
    built: Vec<u8>,
) -> Edition {
    let digest = sha256_hex(&built);
    shelf.publish_packages(&[(format!("{PLUGIN}-{version}.acpkg"), built)]);
    world.sync().await;
    world.take_offer(PLUGIN).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let mut c = cloud.connection().await.expect("a connection");
    let active = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await;
    let active = active.expect("the standing").active.expect("an app");
    let opened =
        acloud_apps::pages::opened(&mut c, (DEFAULT_COMPONENT_SCOPE, active), PLUGIN).await;
    let opened = opened.expect("read the page").expect("the app");
    assert_eq!(opened.digest, digest);
    let page = opened.page.expect("a page");
    Edition {
        bundle: page.bundle_digest,
        assets: page.assets_digest.expect("the digest of the assets"),
        digest,
    }
}

pub(super) async fn installed() -> (World, Shelf, Edition) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish_packages(&[(format!("{PLUGIN}-0.1.0.acpkg"), built("0.1.0"))]);
    world.subscribe(&shelf).await;
    let edition = take(&world, &shelf, "0.1.0").await;
    (world, shelf, edition)
}

async fn asked(world: &World, path: &str) -> TestResponse {
    let request = world.app.get(path).acting_as(&world.member);
    request.header("x-acloud-zone", "admin").await
}

async fn seen(world: &World, path: &str) -> u16 {
    asked(world, path).await.status().as_u16()
}

pub(super) fn document_of(edition: &Edition) -> String {
    format!("/plugin-surface/{PLUGIN}/{}/editor", edition.assets)
}

pub(super) fn bundle_of(edition: &Edition) -> String {
    format!("/apps/{PLUGIN}/bundle/{}.js", edition.bundle)
}

pub(super) async fn folder_of(world: &World, edition: &Edition) -> String {
    let shown = asked(world, &document_of(edition)).await;
    shown.assert_ok();
    let text = shown.text();
    let from = text.find("/plugin-assets/").expect("the folder");
    let (folder, _) = text[from..].split_once('"').expect("its end");
    folder.trim_end_matches("/editor.js").to_owned()
}

async fn status(world: &World, path: &str) -> u16 {
    world.app.get(path).await.status().as_u16()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_surface_gets_a_sealed_document_and_only_the_assets_of_its_version() {
    let (world, _shelf, edition) = installed().await;
    let assets = &edition.assets;
    let document = document_of(&edition);
    let base = format!("/plugin-assets/{PLUGIN}/{assets}/sealed");
    let given = folder_of(&world, &edition).await;
    assert!(given.starts_with(&base), "{given}");

    let shown = asked(&world, &document).await;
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
        policy.contains(&format!("{given}/ 'wasm-unsafe-eval'")),
        "{policy}"
    );
    assert!(policy.contains("form-action 'none'"), "{policy}");
    assert!(!policy.contains("allow-same-origin"), "{policy}");
    assert!(shown.text().contains(&format!("{given}/editor.js")));
    assert_ne!(status(&world, &document).await, 200);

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

    others_find_nothing(&world, assets, &base).await;

    let (code, body) = world
        .admin_send(
            "PUT",
            &format!("/admin/plugins/{PLUGIN}/component-desired"),
            json!({ "enabled": false }),
        )
        .await;
    assert_eq!(code, 302, "{body}");
    assert_eq!(seen(&world, &document).await, 404);
    for folder in [base, given] {
        assert_eq!(status(&world, &format!("{folder}/editor.js")).await, 404);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_two_updates_back_still_gets_what_it_asks_for_only_then() {
    let (world, shelf, first) = installed().await;
    let folder = folder_of(&world, &first).await;
    let second = take(&world, &shelf, "0.2.0").await;
    let third = take(&world, &shelf, "0.3.0").await;

    for edition in [&first, &second, &third] {
        let icon = format!("/plugin-surface/{PLUGIN}/{}/files/later.js", edition.assets);
        for path in [document_of(edition), bundle_of(edition), icon] {
            assert_eq!(seen(&world, &path).await, 200, "{path}");
        }
    }
    let later = world.app.get(format!("{folder}/later.js")).await;
    later.assert_ok();
    assert!(later.text().ends_with("export default '0.1.0'\n"));

    let plain = format!("/plugin-assets/{PLUGIN}/{}/sealed", first.assets);
    let (owner, _) = folder.rsplit_once('.').expect("a pass");
    let of_second = folder_of(&world, &second).await;
    let (_, borrowed) = of_second.rsplit_once('.').expect("a pass");
    for refused in [plain, format!("{owner}.{borrowed}"), format!("{owner}.")] {
        let path = format!("{refused}/later.js");
        assert_eq!(status(&world, &path).await, 404, "{path}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_earlier_edition_ends_with_the_right_to_open_the_app() {
    let (world, shelf, first) = installed().await;
    let later = format!("{}/later.js", folder_of(&world, &first).await);
    take(&world, &shelf, "0.2.0").await;
    assert_eq!(status(&world, &later).await, 200);

    let (code, body) = world
        .admin_send(
            "PUT",
            &format!("/admin/users/{}", world.member.user.id),
            json!({ "displayName": "Mia Member", "email": null, "quotaBytes": null, "isAdmin": false, "isDisabled": true }),
        )
        .await;
    assert!(code < 400, "{body}");

    assert_eq!(status(&world, &later).await, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rollback_ends_the_earlier_editions() {
    let (world, shelf, first) = installed().await;
    let second = take(&world, &shelf, "0.2.0").await;
    let later = format!("{}/later.js", folder_of(&world, &second).await);
    take(&world, &shelf, "0.3.0").await;
    let active = world.status().await["active"]["generation"].as_i64();
    let (code, body) = world.rollback(active.expect("a generation") - 2).await;
    assert_eq!(code, 302, "{body}");

    assert_eq!(seen(&world, &document_of(&first)).await, 200);
    assert_eq!(seen(&world, &document_of(&second)).await, 404);
    assert_eq!(seen(&world, &bundle_of(&second)).await, 404);
    assert_eq!(status(&world, &later).await, 404);
}

async fn others_find_nothing(world: &World, assets: &str, base: &str) {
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
        assert_eq!(seen(world, &path).await, 404, "{path}");
    }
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

#[tokio::test(flavor = "multi_thread")]
async fn an_update_whose_compressed_file_cannot_be_kept_changes_nothing() {
    let (world, shelf, first) = installed().await;
    let smaller = acloud_apps::brotli_of(words_of("0.2.0").as_bytes()).expect("compressed");
    let hash = blake3::hash(&smaller).to_hex().to_string();
    let folder = world.database.blob_directory();
    let place = folder.join(&hash[..2]).join(&hash[2..4]).join(&hash);
    std::fs::create_dir_all(place.join("in the way")).expect("something in the way");
    shelf.publish_packages(&[(format!("{PLUGIN}-0.2.0.acpkg"), built("0.2.0"))]);
    world.sync().await;
    let (before, _) = world.traces().await;

    let offer = world.offer(PLUGIN).await;
    let (status, body) = world.take(PLUGIN, confirming(&offer)).await;

    assert!(status >= 400, "{status} {body}");
    assert_eq!(world.traces().await.0, before);
    assert_eq!(seen(&world, &document_of(&first)).await, 200);
    std::fs::remove_dir_all(&place).expect("the way is free");
    let second = take(&world, &shelf, "0.2.0").await;
    let words = format!("/plugin-surface/{PLUGIN}/{}/files/engine", second.assets);
    for file in ["words.json", "edition.json"] {
        let request = world
            .app
            .get(format!("{words}/{file}"))
            .acting_as(&world.member);
        let request = request.header("x-acloud-zone", "admin");
        let small = request.header("accept-encoding", "br").await;
        small.assert_ok().assert_header("content-encoding", "br");
    }
}

const PROBE_PAGE: &str = r#"{"name":"Page probe","icon":"note","nav":[],"surfaces":{"first":{"script":"first.js"},"second":{"script":"second.js"}}}"#;
const FIRST_SHEET: &str = include_str!("../../resources/e2e-plugins/surface/first.js");
const SECOND_SHEET: &str = include_str!("../../resources/e2e-plugins/surface/second.js");
const LATER: &str = "export const edition = 'edition-name'\n";
const WORKER: &str = "onmessage = () => postMessage('worker of edition-name')\n";
const LATER_FONT: &[u8] = include_bytes!("../../../site/assets/fonts/inter.woff2");

fn probe_as(version: &str, probe: &[u8], page: &str) -> Vec<u8> {
    let signer = SigningKey::from_bytes(&[42; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let signature = sign_bytes(probe, &signer);
    let admitted = verify_component_package(probe, &sha256_hex(probe), &key, &signature)
        .expect("the built package");
    let mut files = admitted.files().clone();
    let manifest = files.remove("manifest.toml").expect("a manifest");
    let manifest = String::from_utf8(manifest)
        .expect("text")
        .replacen("0.1.0", version, 1)
        .replacen("scopes = [", "scopes = [\"acloud:surface\", ", 1);
    files.insert("component.wasm".to_owned(), admitted.component().to_vec());
    let named = |text: &str| text.replace("edition-name", version).into_bytes();
    for (path, bytes) in [
        ("page/page.js", named(page)),
        ("page/page.json", named(PROBE_PAGE)),
        ("assets/first.js", named(FIRST_SHEET)),
        ("assets/second.js", named(SECOND_SHEET)),
        ("assets/later.js", named(LATER)),
        ("assets/worker.js", named(WORKER)),
        ("assets/later.woff2", LATER_FONT.to_vec()),
        ("assets/later.wasm", ENGINE.to_vec()),
    ] {
        files.insert(path.to_owned(), bytes);
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    build_acpkg(&manifest, &files).expect("build the package")
}

#[test]
#[ignore = "writes the registries that earlier-edition.spec.ts and surface-sign-in.spec.ts serve"]
fn writes_the_editions_of_the_browser_test() {
    let variable = |name: &str| std::env::var(name).expect("the browser test sets it");
    let directory = PathBuf::from(variable("ACLOUD_E2E_REGISTRY"));
    let base = variable("ACLOUD_E2E_REGISTRY_URL");
    let probe = std::fs::read(variable("ACLOUD_PAGE_PACKAGE")).expect("the built package");
    let page = std::fs::read_to_string(variable("ACLOUD_PAGE_BUNDLE")).expect("the built page");
    let mut packages = Vec::new();
    for version in ["0.1.0", "0.2.0", "0.3.0"] {
        let package = directory.join(format!("page-probe-{version}.acpkg"));
        std::fs::write(&package, probe_as(version, &probe, &page)).expect("write the package");
        packages.push(package);
        let edition = directory.join(version);
        std::fs::create_dir_all(&edition).expect("make the folder");
        write_index(&edition, &base, &packages);
    }
}

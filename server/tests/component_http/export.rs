use std::path::{Path, PathBuf};

use acloud_plugins::{build_acpkg, sha256_hex, sign_bytes};
use ed25519_dalek::SigningKey;
use serde_json::{Value, json};

use crate::component_http::fixtures::{self, Fixture};
use crate::component_http::world::{FRONT, MIDDLE, TAIL};

const ASKS: &str =
    "[capabilities]\nscopes = [\"acloud:platform/config\"]\nhttp = [\"api.example.test\"]\n";
const ASKS_UNHEARD: &str = "[capabilities]\nscopes = [\"vendor:unheard\"]\n";
const SIGNING_SEED: [u8; 32] = [42; 32];

struct Registry {
    directory: PathBuf,
    base: String,
    signer: SigningKey,
}

impl Registry {
    fn package(&self, id: &str, version: &str, fixture: Fixture, asks: &str) -> Value {
        let component = fixtures::build(fixture).expect("build the guest component");
        let manifest = format!(
            "id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\nruntime = \"component\"\nentry = \"component.wasm\"\n{asks}{}",
            fixture.provides()
        );
        let package = build_acpkg(&manifest, &[("component.wasm", &component)]).expect("package");
        let file = format!("{id}-{version}.acpkg");
        std::fs::write(self.directory.join(&file), &package).expect("write the package");
        json!({
            "id": id, "name": id, "version": version, "runtime": "component",
            "downloadUrl": format!("{}/{file}", self.base), "sha256": sha256_hex(&package),
            "signatureEd25519": sign_bytes(&package, &self.signer),
        })
    }

    fn index(&self, name: &str, entries: &[&Value]) {
        let index = serde_json::to_vec(&entries).expect("index");
        write(
            &self.directory.join(format!("{name}.sig")),
            sign_bytes(&index, &self.signer).as_bytes(),
        );
        write(&self.directory.join(name), &index);
    }
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).expect("write the registry");
}

#[test]
#[ignore = "writes the registry that resources/e2e/plugin-engine.spec.ts serves"]
fn writes_the_browser_test_registry() {
    let variable = |name: &str| std::env::var(name).expect("the browser test sets it");
    let registry = Registry {
        directory: variable("ACLOUD_E2E_REGISTRY").into(),
        base: variable("ACLOUD_E2E_REGISTRY_URL"),
        signer: SigningKey::from_bytes(&SIGNING_SEED),
    };
    let front = registry.package(FRONT, "1.0.0", Fixture::Front, "");
    let middle = registry.package(MIDDLE, "1.0.0", Fixture::Middle, "");
    let unheard = registry.package(TAIL, "0.9.0", Fixture::Tail, ASKS_UNHEARD);
    let tail = registry.package(TAIL, "1.0.0", Fixture::Tail, ASKS);
    let upgraded = registry.package(TAIL, "1.0.1", Fixture::UpgradedTail, ASKS);
    registry.index("unheard.json", &[&unheard]);
    registry.index("index.json", &[&front, &middle, &tail]);
    registry.index("upgrade.json", &[&front, &middle, &upgraded]);
    write(
        &registry.directory.join("public.key"),
        hex::encode(registry.signer.verifying_key().to_bytes()).as_bytes(),
    );
}

use acloud_plugins::{RegistryPackageEntry, artwork, build_acpkg, verify_component_package};
use ed25519_dalek::SigningKey;

use crate::component_http::fixtures::{self, Fixture};

pub fn package(
    id: &str,
    version: &str,
    fixture: Fixture,
    sections: &str,
    files: &[(&str, &[u8])],
) -> Vec<u8> {
    let component = fixtures::build(fixture).expect("build the guest component");
    let manifest = format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\nruntime = \"component\"\nentry = \"component.wasm\"\n{sections}{}",
        fixture.provides()
    );
    let mut all = vec![("component.wasm", component.as_slice())];
    all.extend_from_slice(files);
    build_acpkg(&manifest, &all).expect("build package")
}

pub(super) fn seed(id: &str) -> u8 {
    id.bytes().fold(7, u8::wrapping_add)
}

pub(super) fn list(entry: &mut RegistryPackageEntry, package: &[u8], signer: &SigningKey) {
    let key = hex::encode(signer.verifying_key().to_bytes());
    let Ok(admitted) =
        verify_component_package(package, &entry.sha256, &key, &entry.signature_ed25519)
    else {
        return;
    };
    let listing = admitted.manifest().listing.clone();
    entry.artwork = artwork::declared(&listing)
        .into_iter()
        .filter_map(|(role, path)| artwork::describe(role, path, admitted.files().get(path)?).ok())
        .collect();
    entry.listing = listing;
}

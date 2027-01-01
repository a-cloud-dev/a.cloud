use std::path::PathBuf;

use acloud_plugins::{
    RegistryPackageEntry, artwork, sha256_hex, sign_bytes, verify_component_package,
};
use ed25519_dalek::SigningKey;
use serde_json::json;

pub(super) fn registry_index(base: &str, packages: &[PathBuf], signer: &SigningKey) -> String {
    let base = base.trim_end_matches('/');
    let public_key = hex::encode(signer.verifying_key().to_bytes());
    let entries: Vec<_> = packages
        .iter()
        .map(|file| listed(base, file, &public_key, signer))
        .collect();
    let generated_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock after 1970")
        .as_secs();
    json!({
        "version": 1,
        "name": "Fixtures",
        "generated_at": generated_at,
        "public_key_ed25519": public_key,
        "packages": entries,
        "highlighted": null,
    })
    .to_string()
}

fn listed(
    base: &str,
    file: &PathBuf,
    public_key: &str,
    signer: &SigningKey,
) -> RegistryPackageEntry {
    let bytes = std::fs::read(file).expect("read the package");
    let sha256 = sha256_hex(&bytes);
    let signature = sign_bytes(&bytes, signer);
    let admitted = verify_component_package(&bytes, &sha256, public_key, &signature)
        .expect("an admitted package");
    let manifest = admitted.manifest().clone();
    let filename = file
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a file name");
    RegistryPackageEntry {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        min_acloud: Some(manifest.min_acloud),
        description: manifest.description,
        category: manifest.category,
        runtime: manifest.runtime,
        author: manifest.author,
        min_zone: manifest.network.default_min_zone,
        depends_on: manifest.network.depends_on,
        scopes: manifest.capabilities.scopes,
        http_hosts: manifest.capabilities.http,
        ports: manifest.ports.clone(),
        connects: manifest.connects,
        lookups: manifest.lookups,
        icon_url: None,
        artwork: artwork::from_files(&manifest.listing, admitted.files()).expect("artwork"),
        listing: manifest.listing,
        video_url: None,
        download_url: format!("{base}/{filename}"),
        sha256,
        signature_ed25519: signature,
        author_signature: None,
    }
}

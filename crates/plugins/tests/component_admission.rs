#![cfg(feature = "component-preview")]

use std::error::Error;

use acloud_plugins::{
    error::PluginError,
    manifest::PluginManifest,
    package::{build_acpkg, sha256_hex, verify_and_extract, verify_component_package},
};
use ed25519_dalek::{Signer, SigningKey};

const ENTRY: &str = "components/plugin.wasm";
const COMPONENT: &str = "(component)";
const COMPONENT_MANIFEST: &str = r#"
id = "test-component"
name = "Test Component"
version = "1.0.0"
runtime = "component"
entry = "components/plugin.wasm"
"#;
const LEGACY_MANIFEST: &str = r#"
id = "test-legacy"
name = "Test Legacy"
version = "1.0.0"
runtime = "wasm"
entry = "plugin.wasm"
"#;

fn sign(bytes: &[u8], seed: u8) -> (String, String, String) {
    let signer = SigningKey::from_bytes(&[seed; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let signature = hex::encode(signer.sign(bytes).to_bytes());
    (sha256_hex(bytes), key, signature)
}

#[test]
fn admits_two_independent_components_only_in_the_explicit_api() -> Result<(), Box<dyn Error>> {
    let other_manifest = COMPONENT_MANIFEST.replace("test-component", "other-component");
    let other_component = r#"(component (type (func (result u32))))"#;
    for (manifest, wat, seed) in [
        (COMPONENT_MANIFEST, COMPONENT, 3),
        (other_manifest.as_str(), other_component, 7),
    ] {
        let component = wat::parse_str(wat)?;
        let bytes = build_acpkg(manifest, None, &[(ENTRY, &component)])?;
        let (digest, key, signature) = sign(&bytes, seed);
        let admitted = verify_component_package(&bytes, &digest, &key, &signature)?;
        assert_eq!(admitted.manifest().runtime, "component");
        assert_eq!(admitted.sha256(), digest);
        assert_eq!(admitted.component(), component);
        assert!(matches!(
            PluginManifest::parse_toml(manifest),
            Err(PluginError::InvalidManifest(_))
        ));
        assert!(matches!(
            verify_and_extract(&bytes, Some(&digest), Some((&key, &signature))),
            Err(PluginError::InvalidManifest(_))
        ));
    }
    Ok(())
}

#[test]
fn requires_digest_and_detached_signature_from_a_trusted_key() -> Result<(), Box<dyn Error>> {
    let component = wat::parse_str(COMPONENT)?;
    let bytes = build_acpkg(COMPONENT_MANIFEST, None, &[(ENTRY, &component)])?;
    let (digest, key, signature) = sign(&bytes, 3);
    let (_, unexpected_key, _) = sign(&bytes, 7);
    for (expected, trusted, detached) in [
        ("", key.as_str(), signature.as_str()),
        (digest.as_str(), key.as_str(), ""),
        (digest.as_str(), unexpected_key.as_str(), signature.as_str()),
    ] {
        assert!(matches!(
            verify_component_package(&bytes, expected, trusted, detached),
            Err(PluginError::InvalidSignature(_))
        ));
    }
    let different_contents = build_acpkg(
        COMPONENT_MANIFEST,
        None,
        &[(ENTRY, &component), ("asset.txt", b"changed")],
    )?;
    assert!(matches!(
        verify_component_package(&different_contents, &digest, &key, &signature),
        Err(PluginError::InvalidSignature(_))
    ));
    assert!(matches!(
        verify_component_package(
            &different_contents,
            &sha256_hex(&different_contents),
            &key,
            &signature
        ),
        Err(PluginError::InvalidSignature(_))
    ));
    Ok(())
}

#[test]
fn rejects_missing_ambiguous_malformed_or_core_wasm_entries() -> Result<(), Box<dyn Error>> {
    let component = wat::parse_str(COMPONENT)?;
    let core = wat::parse_str("(module)")?;
    let mut malformed = component.clone();
    malformed.push(0x01);
    let duplicated = [(ENTRY, component.as_slice()), (ENTRY, component.as_slice())];
    let wrong_key = [("other.wasm", component.as_slice())];
    let invalid = [(ENTRY, malformed.as_slice())];
    let core_file = [(ENTRY, core.as_slice())];
    for (manifest, entries) in [
        (COMPONENT_MANIFEST, wrong_key.as_slice()),
        (COMPONENT_MANIFEST, duplicated.as_slice()),
        (COMPONENT_MANIFEST, invalid.as_slice()),
        (COMPONENT_MANIFEST, core_file.as_slice()),
    ] {
        let bytes = build_acpkg(manifest, None, entries)?;
        let (digest, key, signature) = sign(&bytes, 3);
        assert!(verify_component_package(&bytes, &digest, &key, &signature).is_err());
    }
    Ok(())
}

#[test]
fn rejects_an_implicit_entry_even_when_default_artifact_exists() -> Result<(), Box<dyn Error>> {
    let component = wat::parse_str(COMPONENT)?;
    let implicit = COMPONENT_MANIFEST.replace("entry = \"components/plugin.wasm\"", "");
    let bytes = build_acpkg(&implicit, None, &[("plugin.wasm", &component)])?;
    let (digest, key, signature) = sign(&bytes, 3);
    assert!(matches!(
        verify_component_package(&bytes, &digest, &key, &signature),
        Err(PluginError::InvalidManifest(_))
    ));
    Ok(())
}

#[test]
fn preserves_legacy_admission_without_admitting_it_as_a_component() -> Result<(), Box<dyn Error>> {
    let wasm = wat::parse_str("(module)")?;
    let bytes = build_acpkg(LEGACY_MANIFEST, Some(&wasm), &[])?;
    let (digest, key, signature) = sign(&bytes, 3);
    let legacy = verify_and_extract(&bytes, Some(&digest), Some((&key, &signature)))?;
    assert_eq!(legacy.wasm.as_deref(), Some(wasm.as_slice()));
    assert!(matches!(
        verify_component_package(&bytes, &digest, &key, &signature),
        Err(PluginError::InvalidManifest(_))
    ));
    Ok(())
}

#[test]
#[ignore = "requires independently compiled provider, consumer and wrong-type WIT fixtures"]
fn signed_compiled_wit_receipts() -> Result<(), Box<dyn Error>> {
    use serde_json::json;
    use std::{env, fs, path::PathBuf};

    let output =
        PathBuf::from(env::var_os("SIGNED_WIT_STAGE_DIR").ok_or("missing staging directory")?);
    let cases = [
        ("provider", "independent-provider", "1.0.0", "export", 3u8),
        ("consumer", "independent-consumer", "1.0.0", "import", 7u8),
        (
            "mismatched-provider",
            "independent-provider",
            "2.0.0",
            "export",
            3u8,
        ),
    ];
    let mut receipts = serde_json::Map::new();
    for (name, id, version, direction, signer) in cases {
        let component = fs::read(output.join(format!("{name}.wasm")))?;
        let manifest = COMPONENT_MANIFEST
            .replace("test-component", id)
            .replace("1.0.0", version);
        let package = build_acpkg(&manifest, None, &[(ENTRY, &component)])?;
        let (expected, authority, signature) = sign(&package, signer);
        let admitted = verify_component_package(&package, &expected, &authority, &signature)?;
        let manifest = admitted.manifest();
        assert_eq!(manifest.id, id);
        assert_eq!(manifest.version, version);
        assert_eq!(admitted.component(), component);
        fs::write(
            output.join(format!("verified-{name}.wasm")),
            admitted.component(),
        )?;
        receipts.insert(
            name.to_owned(),
            json!({
                "plugin_id": manifest.id,
                "version": manifest.version,
                "digest": admitted.sha256(),
                "authority": authority,
                "direction": direction,
            }),
        );
    }
    assert_ne!(
        receipts["provider"]["authority"],
        receipts["consumer"]["authority"]
    );
    fs::write(output.join("receipts.json"), serde_json::to_vec(&receipts)?)?;
    Ok(())
}

use std::error::Error;

use acloud_plugins::{
    error::PluginError,
    package::{build_acpkg, sha256_hex, verify_component_package},
    sdk::pack_plugin_dir,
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
        let bytes = build_acpkg(manifest, &[(ENTRY, &component)])?;
        let (digest, key, signature) = sign(&bytes, seed);
        let admitted = verify_component_package(&bytes, &digest, &key, &signature)?;
        assert_eq!(admitted.manifest().runtime, "component");
        assert_eq!(admitted.sha256(), digest);
        assert_eq!(admitted.component(), component);
    }
    Ok(())
}

#[test]
fn requires_digest_and_detached_signature_from_a_trusted_key() -> Result<(), Box<dyn Error>> {
    let component = wat::parse_str(COMPONENT)?;
    let bytes = build_acpkg(COMPONENT_MANIFEST, &[(ENTRY, &component)])?;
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
        let bytes = build_acpkg(manifest, entries)?;
        let (digest, key, signature) = sign(&bytes, 3);
        assert!(verify_component_package(&bytes, &digest, &key, &signature).is_err());
    }
    Ok(())
}

#[test]
fn rejects_an_implicit_entry_even_when_default_artifact_exists() -> Result<(), Box<dyn Error>> {
    let component = wat::parse_str(COMPONENT)?;
    let implicit = COMPONENT_MANIFEST.replace("entry = \"components/plugin.wasm\"", "");
    let bytes = build_acpkg(&implicit, &[("plugin.wasm", &component)])?;
    let (digest, key, signature) = sign(&bytes, 3);
    assert!(matches!(
        verify_component_package(&bytes, &digest, &key, &signature),
        Err(PluginError::InvalidManifest(_))
    ));
    Ok(())
}

#[test]
fn a_package_of_the_old_host_is_refused_with_its_reason() -> Result<(), Box<dyn Error>> {
    let wasm = wat::parse_str("(module)")?;
    let bytes = build_acpkg(LEGACY_MANIFEST, &[("plugin.wasm", &wasm)])?;
    let (digest, key, signature) = sign(&bytes, 3);
    let refused = verify_component_package(&bytes, &digest, &key, &signature);
    assert!(refused.is_err_and(|error| error.to_string().contains("old plugin format")));
    Ok(())
}

#[test]
fn an_id_the_cloud_uses_itself_is_neither_packed_nor_admitted() -> Result<(), Box<dyn Error>> {
    let component = wat::parse_str(COMPONENT)?;
    for id in ["platform", "files"] {
        let manifest = COMPONENT_MANIFEST.replace("test-component", id);
        let folder = tempfile::tempdir()?;
        std::fs::create_dir(folder.path().join("components"))?;
        std::fs::write(folder.path().join("plugin.toml"), &manifest)?;
        std::fs::write(folder.path().join(ENTRY), &component)?;
        let bytes = build_acpkg(&manifest, &[(ENTRY, &component)])?;
        let (digest, key, signature) = sign(&bytes, 3);

        let packed = pack_plugin_dir(folder.path(), None).err();
        let admitted = verify_component_package(&bytes, &digest, &key, &signature).err();

        for refused in [packed, admitted] {
            let said = refused.map(|error| error.to_string()).unwrap_or_default();
            assert!(said.contains("belongs to a.cloud itself"), "{id}: {said}");
        }
    }
    Ok(())
}

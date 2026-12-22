use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use ed25519_dalek::SigningKey;

use acloud_plugins::sdk::{generate_keypair_hex, pack_plugin_dir, parse_signing_key};
use acloud_plugins::{PackageSignature, verify_and_extract};

type Snapshot = BTreeMap<PathBuf, (SystemTime, u64)>;

fn record(path: &Path, snapshot: &mut Snapshot) -> io::Result<()> {
    let metadata = match path.symlink_metadata() {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if metadata.is_dir() {
        for entry in fs::read_dir(path)? {
            record(&entry?.path(), snapshot)?;
        }
    } else if metadata.is_file() {
        snapshot.insert(path.to_owned(), (metadata.modified()?, metadata.len()));
    } else {
        return Err(io::Error::other(format!(
            "expected a regular file or directory: {}",
            path.display()
        )));
    }
    Ok(())
}

fn inputs(dir: &Path) -> io::Result<Snapshot> {
    let mut snapshot = Snapshot::new();
    for name in ["plugin.toml", "plugin.wat", "plugin.wasm", "assets"] {
        record(&dir.join(name), &mut snapshot)?;
    }
    Ok(snapshot)
}

struct DevKey {
    signing: SigningKey,
    public_key_hex: String,
}

fn persist(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing output directory"))?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.persist(path)?;
    Ok(())
}

fn dev_key(dir: &Path) -> Result<DevKey, Box<dyn std::error::Error>> {
    let path = dir.join("target/dev-signing.key");
    if !path.is_file() {
        let (secret, _) = generate_keypair_hex()?;
        persist(&path, secret.as_bytes())?;
    }
    let signing = parse_signing_key(&fs::read_to_string(path)?)?;
    let public_key_hex = hex::encode(signing.verifying_key().to_bytes());
    Ok(DevKey {
        signing,
        public_key_hex,
    })
}

fn rebuild(dir: &Path, out: &Path, key: &DevKey) -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    if dir.join("plugin.wat").is_file() && dir.join("plugin.wasm").is_file() {
        return Err("select one source: plugin.wat or plugin.wasm, not both".into());
    }
    let built = pack_plugin_dir(dir, Some(&key.signing))?;
    let signature_hex = built.signature.ok_or("the package was not signed")?;
    let signature = PackageSignature {
        public_key_hex: &key.public_key_hex,
        signature_hex: &signature_hex,
    };
    let extracted = verify_and_extract(&built.bytes, Some(&built.sha256), signature)?;
    if let Some(module) = extracted.wasm {
        wasmparser::validate(&module)?;
    }
    persist(out, &built.bytes)?;
    persist(&out.with_extension("acpkg.sig"), signature_hex.as_bytes())?;
    super::out_line(&format!(
        "{} v{} → {} ({:.1} ms)",
        built.manifest.id,
        built.manifest.version,
        out.display(),
        start.elapsed().as_secs_f64() * 1000.0
    ));
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let [path] = args else {
        return Err("usage: acloud-plugin dev <plugin-directory>".into());
    };
    let dir = Path::new(path);
    if !dir.join("plugin.toml").is_file() {
        return Err(format!("missing {path}/plugin.toml"));
    }
    let out = dir.join("target/dev.acpkg");
    let key = dev_key(dir).map_err(|error| error.to_string())?;
    super::out_line(&format!(
        "Watching plugin sources. Press Ctrl+C to stop.\nPackages are signed with a local development key. Trust its public key on a local test server: {}",
        key.public_key_hex
    ));
    let mut previous = None;
    loop {
        let current = inputs(dir).map_err(|error| error.to_string());
        if previous.as_ref() != Some(&current) {
            match &current {
                Ok(_) => {
                    if let Err(error) = rebuild(dir, &out, &key) {
                        super::err_line(&format!("build failed: {error}"));
                    }
                }
                Err(error) => super::err_line(error),
            }
            previous = Some(current);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acloud_plugins::sdk::init_plugin_dir;

    #[test]
    fn watches_only_inputs_and_preserves_last_good_package()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        init_plugin_dir(dir, "demo", "Demo", "vpn")?;
        let out = dir.join("target/dev.acpkg");
        let key = dev_key(dir)?;
        assert_eq!(key.public_key_hex, dev_key(dir)?.public_key_hex);
        let before = inputs(dir)?;
        rebuild(dir, &out, &key)?;
        assert_eq!(before, inputs(dir)?);
        let original = fs::read(&out)?;
        fs::write(dir.join("plugin.wat"), "invalid")?;
        assert!(rebuild(dir, &out, &key).is_err());
        assert_eq!(original, fs::read(&out)?);
        fs::write(dir.join("plugin.wat"), "(module)")?;
        fs::write(dir.join("plugin.wasm"), wat::parse_str("(module)")?)?;
        assert!(rebuild(dir, &out, &key).is_err());
        fs::remove_file(dir.join("plugin.wat"))?;
        fs::write(dir.join("plugin.wasm"), b"broken")?;
        assert!(rebuild(dir, &out, &key).is_err());
        assert_eq!(original, fs::read(&out)?);
        fs::write(dir.join("plugin.wasm"), wat::parse_str("(module)")?)?;
        fs::create_dir(dir.join("assets/nested"))?;
        let asset = dir.join("assets/nested/page.txt");
        fs::write(&asset, "updated")?;
        let changed = inputs(dir)?;
        assert_ne!(before, changed);
        rebuild(dir, &out, &key)?;
        let signature_hex = fs::read_to_string(out.with_extension("acpkg.sig"))?;
        let signature = PackageSignature {
            public_key_hex: &key.public_key_hex,
            signature_hex: &signature_hex,
        };
        let package = verify_and_extract(&fs::read(out)?, None, signature)?;
        assert_eq!(package.files["assets/nested/page.txt"], b"updated");
        fs::remove_file(asset)?;
        assert_ne!(inputs(dir)?, changed);
        Ok(())
    }
}

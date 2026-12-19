use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use acloud_plugins::{sdk::pack_plugin_dir, verify_and_extract};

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

fn rebuild(dir: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    if dir.join("plugin.wat").is_file() && dir.join("plugin.wasm").is_file() {
        return Err("select one source: plugin.wat or plugin.wasm, not both".into());
    }
    let built = pack_plugin_dir(dir, None)?;
    let extracted = verify_and_extract(&built.bytes, Some(&built.sha256), None)?;
    if let Some(module) = extracted.wasm {
        wasmparser::validate(&module)?;
    }
    let parent = out
        .parent()
        .ok_or_else(|| io::Error::other("missing output directory"))?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(&built.bytes)?;
    tmp.persist(out)?;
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
    super::out_line("Watching plugin sources. Local unsigned packages only. Press Ctrl+C to stop.");
    let mut previous = None;
    loop {
        let current = inputs(dir).map_err(|error| error.to_string());
        if previous.as_ref() != Some(&current) {
            match &current {
                Ok(_) => {
                    if let Err(error) = rebuild(dir, &out) {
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
        let before = inputs(dir)?;
        rebuild(dir, &out)?;
        assert_eq!(before, inputs(dir)?);
        let original = fs::read(&out)?;
        fs::write(dir.join("plugin.wat"), "invalid")?;
        assert!(rebuild(dir, &out).is_err());
        assert_eq!(original, fs::read(&out)?);
        fs::write(dir.join("plugin.wat"), "(module)")?;
        fs::write(dir.join("plugin.wasm"), wat::parse_str("(module)")?)?;
        assert!(rebuild(dir, &out).is_err());
        fs::remove_file(dir.join("plugin.wat"))?;
        fs::write(dir.join("plugin.wasm"), b"broken")?;
        assert!(rebuild(dir, &out).is_err());
        assert_eq!(original, fs::read(&out)?);
        fs::write(dir.join("plugin.wasm"), wat::parse_str("(module)")?)?;
        fs::create_dir(dir.join("assets/nested"))?;
        let asset = dir.join("assets/nested/page.txt");
        fs::write(&asset, "updated")?;
        let changed = inputs(dir)?;
        assert_ne!(before, changed);
        rebuild(dir, &out)?;
        let package = verify_and_extract(&fs::read(out)?, None, None)?;
        assert_eq!(package.files["assets/nested/page.txt"], b"updated");
        fs::remove_file(asset)?;
        assert_ne!(inputs(dir)?, changed);
        Ok(())
    }
}

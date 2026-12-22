use crate::error::{Error, Result};
use flate2::{Compression, write::GzEncoder};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const ENGINES: &[&str] = &["word", "grid", "deck", "pdf"];
const MANIFEST: &str = "crates/engines/Cargo.toml";
const BUDGET: &str = "crates/engines/size-budget.toml";
const GROWTH_PERCENT: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Sizes {
    pub raw: u64,
    pub gzip: u64,
    pub brotli: u64,
}

pub fn measure(bytes: &[u8]) -> Result<Sizes> {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
    gzip.write_all(bytes)?;
    let gzip = gzip.finish()?;
    let mut brotli = Vec::new();
    let params = brotli::enc::BrotliEncoderParams {
        quality: 11,
        lgwin: 24,
        ..Default::default()
    };
    brotli::BrotliCompress(&mut &bytes[..], &mut brotli, &params)?;
    Ok(Sizes {
        raw: bytes.len() as u64,
        gzip: gzip.len() as u64,
        brotli: brotli.len() as u64,
    })
}

fn measure_all(modules: &[Vec<u8>]) -> Result<Vec<Sizes>> {
    std::thread::scope(|scope| {
        let running: Vec<_> = modules
            .iter()
            .map(|bytes| scope.spawn(|| measure(bytes)))
            .collect();
        running
            .into_iter()
            .map(|one| {
                one.join()
                    .map_err(|_| Error::new("measuring a module stopped early"))?
            })
            .collect()
    })
}

pub fn over_budget(name: &str, now: Sizes, recorded: Sizes) -> Vec<String> {
    [
        ("raw", now.raw, recorded.raw),
        ("gzip", now.gzip, recorded.gzip),
        ("brotli", now.brotli, recorded.brotli),
    ]
    .into_iter()
    .filter(|(_, now, recorded)| *now * 100 > *recorded * (100 + GROWTH_PERCENT))
    .map(|(kind, now, recorded)| {
        format!("{name}: {kind} is {now} bytes, more than {GROWTH_PERCENT}% over the recorded {recorded}")
    })
    .collect()
}

fn have(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn target_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("crates/engines/target"), PathBuf::from)
}

fn run(root: &Path, program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .current_dir(root)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::new(format!("`{program} {}` failed", args.join(" "))))
    }
}

fn build(root: &Path, engine: &str) -> Result<Vec<u8>> {
    let package = format!("acloud-engine-{engine}");
    run(
        root,
        "cargo",
        &[
            "build",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
            MANIFEST,
            "-p",
            &package,
        ],
    )?;
    let artifact = target_dir(root)
        .join("wasm32-unknown-unknown/release")
        .join(format!("acloud_engine_{engine}.wasm"));
    let scratch = target_dir(root).join(format!("size-{engine}"));
    let artifact_text = artifact.to_string_lossy().into_owned();
    let scratch_text = scratch.to_string_lossy().into_owned();
    run(
        root,
        "wasm-bindgen",
        &[
            "--target",
            "web",
            "--remove-name-section",
            "--remove-producers-section",
            "--out-dir",
            &scratch_text,
            &artifact_text,
        ],
    )?;
    let module = scratch.join(format!("acloud_engine_{engine}_bg.wasm"));
    let module_text = module.to_string_lossy().into_owned();
    run(root, "wasm-opt", &["-Oz", "-o", &module_text, &module_text])?;
    std::fs::read(&module).map_err(|e| Error::io(&module, &e))
}

fn recorded(root: &Path) -> Result<BTreeMap<String, Sizes>> {
    let path = root.join(BUDGET);
    let text = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, &e))?;
    toml::from_str(&text).map_err(|e| Error::new(format!("{BUDGET}: {e}")))
}

pub fn run_budget(root: &Path, out: &mut impl Write) -> Result<bool> {
    if !have("wasm-bindgen") {
        writeln!(
            out,
            "wasm size: wasm-bindgen is not installed (cargo install wasm-bindgen-cli --version 0.2.130 --locked)"
        )?;
        return Ok(false);
    }
    if !have("wasm-opt") {
        writeln!(
            out,
            "wasm size: wasm-opt is not installed (binaryen version_133, see docs/ci.md)"
        )?;
        return Ok(false);
    }
    let budget = recorded(root)?;
    let mut failures = Vec::new();
    let modules = ENGINES
        .iter()
        .map(|engine| build(root, engine))
        .collect::<Result<Vec<_>>>()?;
    for (engine, now) in ENGINES.iter().zip(measure_all(&modules)?) {
        writeln!(
            out,
            "wasm size {engine}: raw {} gzip {} brotli {}",
            now.raw, now.gzip, now.brotli
        )?;
        match budget.get(*engine) {
            Some(recorded) => failures.extend(over_budget(engine, now, *recorded)),
            None => failures.push(format!("{engine}: no entry in {BUDGET}")),
        }
    }
    for failure in &failures {
        writeln!(out, "FAIL {failure}")?;
    }
    Ok(failures.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORDED: Sizes = Sizes {
        raw: 1000,
        gzip: 400,
        brotli: 300,
    };

    #[test]
    fn growth_up_to_ten_percent_passes_and_more_fails() {
        let ok = Sizes {
            raw: 1100,
            gzip: 440,
            brotli: 330,
        };
        assert!(over_budget("word", ok, RECORDED).is_empty());
        let bad = Sizes {
            raw: 1101,
            gzip: 400,
            brotli: 400,
        };
        assert_eq!(over_budget("word", bad, RECORDED).len(), 2);
    }

    #[test]
    fn shrinking_never_fails() {
        let smaller = Sizes {
            raw: 10,
            gzip: 10,
            brotli: 10,
        };
        assert!(over_budget("word", smaller, RECORDED).is_empty());
    }

    #[test]
    fn measure_compresses_and_counts() {
        let bytes = vec![7u8; 50_000];
        let sizes = measure(&bytes).unwrap();
        assert_eq!(sizes.raw, 50_000);
        assert!(sizes.gzip < 1000 && sizes.brotli < 1000);
    }

    #[test]
    fn the_recorded_file_names_every_engine() {
        let text = include_str!("../../crates/engines/size-budget.toml");
        let parsed: BTreeMap<String, Sizes> = toml::from_str(text).unwrap();
        for engine in ENGINES {
            assert!(parsed.contains_key(*engine), "{engine}");
        }
    }
}

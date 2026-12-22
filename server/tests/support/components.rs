use std::{path::Path, process::Command};

use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy)]
pub(crate) enum Fixture {
    Provider,
    WrongShapeProvider,
    Consumer,
}

impl Fixture {
    fn variant(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Provider => ("provider", &[]),
            Self::WrongShapeProvider => ("wrong-shape", &["--features", "wrong-shape"]),
            Self::Consumer => ("consumer", &["--features", "consumer"]),
        }
    }
}

pub(crate) fn build(fixture: Fixture) -> Result<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components");
    let (name, features) = fixture.variant();
    let target = root.join("target").join(name);
    let status = Command::new(env!("CARGO"))
        .args(["build", "--locked", "--release"])
        .args(["--target", "wasm32-unknown-unknown", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .args(features)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .context("cannot run cargo")?;
    ensure!(
        status.success(),
        "building the {name} fixture failed; is the wasm32-unknown-unknown target installed?"
    );
    let module = std::fs::read(
        target.join("wasm32-unknown-unknown/release/acloud_component_fixtures.wasm"),
    )?;
    wit_component::ComponentEncoder::default()
        .validate(true)
        .module(&module)?
        .encode()
}

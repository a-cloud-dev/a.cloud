use std::{path::Path, process::Command};

use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Fixture {
    Front,
    Middle,
    Tail,
    UpgradedTail,
    WrongShapeTail,
    Notes,
    Hang,
    Caller,
    Vault,
    Gallery,
    NewsGallery,
    Tools,
    Keeper,
    Relay,
    Asker,
    Diary,
    ReshapedDiary,
    DatedDiary,
    WhoDiary,
    CountedGallery,
    Served,
    Hooked,
    Today,
    StuckToday,
    RefusingToday,
    CrashingToday,
    Measured,
}

impl Fixture {
    fn variant(self) -> (&'static str, &'static str) {
        match self {
            Self::Front => ("front", "front"),
            Self::Middle => ("middle", "middle"),
            Self::Tail => ("tail", "tail"),
            Self::UpgradedTail => ("upgraded", "tail,upgraded"),
            Self::WrongShapeTail => ("wrong-shape", "tail,wrong-shape"),
            Self::Notes => ("notes", "notes"),
            Self::Hang => ("hang", "hang"),
            Self::Caller => ("caller", "caller"),
            Self::Vault => ("vault", "vault"),
            Self::Gallery => ("gallery", "gallery"),
            Self::NewsGallery => ("news-gallery", "gallery,news"),
            Self::Tools => ("tools", "tools"),
            Self::Keeper => ("keeper", "keeper"),
            Self::Relay => ("relay", "relay"),
            Self::Asker => ("asker", "asker"),
            Self::Diary => ("diary", "diary"),
            Self::ReshapedDiary => ("reshaped-diary", "diary,reshaped"),
            Self::DatedDiary => ("dated-diary", "diary,dated"),
            Self::WhoDiary => ("who-diary", "diary,who"),
            Self::CountedGallery => ("counted-gallery", "gallery,counted"),
            Self::Served => ("served", "served"),
            Self::Hooked => ("hooked", "hooked"),
            Self::Today => ("today", "today"),
            Self::StuckToday => ("stuck-today", "today,stuck"),
            Self::RefusingToday => ("refusing-today", "today,refusing"),
            Self::CrashingToday => ("crashing-today", "today,crashing"),
            Self::Measured => ("measured", "measured"),
        }
    }
}

pub(crate) fn build(fixture: Fixture) -> Result<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components");
    let (name, features) = fixture.variant();
    let target = root.join("target").join(name);
    let status = Command::new(env!("CARGO"))
        .args(["build", "--locked", "--release", "--features", features])
        .args(["--target", "wasm32-unknown-unknown", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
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

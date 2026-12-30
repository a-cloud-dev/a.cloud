use std::{
    collections::HashMap,
    path::Path,
    process::Command,
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

use anyhow::{Context, Result, ensure};

const PROVIDES_MIDDLE: &str = r#"
[[provides]]
interface = "vendor:chain/middle"
reads = ["label"]
title = { en = "Read labels", de = "Beschriftungen lesen" }
text = { en = "Sees how things are labelled", de = "Sieht, wie Dinge beschriftet sind" }
"#;
const PROVIDES_TAIL: &str = r#"
[[provides]]
interface = "vendor:chain/tail"
reads = ["note"]
title = { en = "Read notes", de = "Notizen lesen" }
text = { en = "Sees the notes of the tail", de = "Sieht die Notizen am Ende" }
"#;
const PROVIDES_VAULT: &str = r#"
[[provides]]
interface = "vendor:worker/vault"
reads = ["look"]
personal = true
title = { en = "Look into the vault", de = "In den Tresor schauen" }
text = { en = "Sees the pages people keep there", de = "Sieht die Seiten, die Personen dort ablegen" }
"#;
const PROVIDES_KEEPER: &str = r#"
[[provides]]
interface = "vendor:jot/keeper"
reads = ["titles"]
changes = ["jot"]
title = { en = "Read and write jottings", de = "Einträge lesen und schreiben" }
text = { en = "Sees the titles kept there and adds new ones", de = "Sieht die Titel dort und fügt neue hinzu" }
"#;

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
    Scanner,
    BrokenScanner,
    BreathingScanner,
    DatedPart,
    Asker,
    Diary,
    ReshapedDiary,
    DatedDiary,
    WhoDiary,
    CountedGallery,
    Served,
    Hooked,
    Badge,
    Today,
    StuckToday,
    RefusingToday,
    CrashingToday,
    Measured,
    Opener,
    Chart,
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
            Self::Scanner => ("scanner", "scanner"),
            Self::BrokenScanner => ("broken-scanner", "scanner,broken"),
            Self::BreathingScanner => ("breathing-scanner", "scanner,breathing"),
            Self::DatedPart => ("dated-part", "service,dated"),
            Self::Asker => ("asker", "asker"),
            Self::Diary => ("diary", "diary"),
            Self::ReshapedDiary => ("reshaped-diary", "diary,reshaped"),
            Self::DatedDiary => ("dated-diary", "diary,dated"),
            Self::WhoDiary => ("who-diary", "diary,who"),
            Self::CountedGallery => ("counted-gallery", "gallery,counted"),
            Self::Served => ("served", "served"),
            Self::Hooked => ("hooked", "hooked"),
            Self::Badge => ("badge", "badge"),
            Self::Today => ("today", "today"),
            Self::StuckToday => ("stuck-today", "today,stuck"),
            Self::RefusingToday => ("refusing-today", "today,refusing"),
            Self::CrashingToday => ("crashing-today", "today,crashing"),
            Self::Measured => ("measured", "measured"),
            Self::Opener => ("opener", "opener"),
            Self::Chart => ("chart", "chart"),
        }
    }

    pub(crate) fn provides(self) -> &'static str {
        match self {
            Self::Middle => PROVIDES_MIDDLE,
            Self::Tail | Self::UpgradedTail | Self::WrongShapeTail => PROVIDES_TAIL,
            Self::Vault => PROVIDES_VAULT,
            Self::Keeper => PROVIDES_KEEPER,
            _ => "",
        }
    }
}

type Built = Arc<Mutex<Option<Vec<u8>>>>;

static BUILT: LazyLock<Mutex<HashMap<&str, Built>>> = LazyLock::new(Mutex::default);

pub(crate) fn build(fixture: Fixture) -> Result<Vec<u8>> {
    let (name, features) = fixture.variant();
    let built = BUILT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(name)
        .or_default()
        .clone();
    let mut built = built.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(component) = &*built {
        return Ok(component.clone());
    }
    let component = compiled(name, features)?;
    *built = Some(component.clone());
    Ok(component)
}

fn compiled(name: &str, features: &str) -> Result<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components");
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

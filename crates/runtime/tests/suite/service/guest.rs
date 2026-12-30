use std::{path::PathBuf, process::Command, sync::OnceLock};

pub fn part() -> &'static [u8] {
    static PART: OnceLock<Vec<u8>> = OnceLock::new();
    PART.get_or_init(|| build("whole", "service"))
}

pub fn broken_part() -> &'static [u8] {
    static PART: OnceLock<Vec<u8>> = OnceLock::new();
    PART.get_or_init(|| build("broken", "service,broken"))
}

pub fn breathing_part() -> &'static [u8] {
    static PART: OnceLock<Vec<u8>> = OnceLock::new();
    PART.get_or_init(|| build("breathing", "service,breathing"))
}

fn build(name: &str, features: &str) -> Vec<u8> {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../server/tests/fixtures/components");
    let checkout = blake3::hash(env!("CARGO_MANIFEST_DIR").as_bytes()).to_hex();
    let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("service-{name}-{}", &checkout[..8]));
    let built = Command::new(env!("CARGO"))
        .args(["build", "--release", "--locked", "--target"])
        .arg("wasm32-unknown-unknown")
        .arg("--target-dir")
        .arg(&target)
        .args(["--features", features])
        .current_dir(&source)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .unwrap();
    assert!(built.success(), "the part does not build");
    let module = target.join("wasm32-unknown-unknown/release/acloud_component_fixtures.wasm");
    wit_component::ComponentEncoder::default()
        .module(&std::fs::read(module).unwrap())
        .unwrap()
        .validate(true)
        .encode()
        .unwrap()
}

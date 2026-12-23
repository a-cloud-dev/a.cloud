use std::path::PathBuf;
use std::sync::OnceLock;

pub fn guest() -> &'static [u8] {
    static GUEST: OnceLock<Vec<u8>> = OnceLock::new();
    GUEST.get_or_init(|| {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/guest");
        let checkout = blake3::hash(env!("CARGO_MANIFEST_DIR").as_bytes()).to_hex();
        let target =
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("probe-{}", &checkout[..8]));
        let built = std::process::Command::new(env!("CARGO"))
            .args(["build", "--release", "--locked", "--target"])
            .arg("wasm32-unknown-unknown")
            .arg("--target-dir")
            .arg(&target)
            .current_dir(&source)
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .status()
            .unwrap();
        assert!(built.success(), "the guest does not build");
        let module =
            std::fs::read(target.join("wasm32-unknown-unknown/release/platform_probe.wasm"))
                .unwrap();
        wit_component::ComponentEncoder::default()
            .module(&module)
            .unwrap()
            .validate(true)
            .encode()
            .unwrap()
    })
}

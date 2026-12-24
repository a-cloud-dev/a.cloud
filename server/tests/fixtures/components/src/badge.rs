use exports::acloud::shell::contributions::{AgendaEntry, Guest};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/shell.wit",
        "wit-badge",
    ],
    world: "vendor:badge/app@1.0.0",
    generate_all,
});

struct Badge;

impl Guest for Badge {
    fn badge() -> Result<u32, String> {
        Ok(3)
    }

    fn agenda(_: i64, _: i64, _: u32) -> Result<Vec<AgendaEntry>, String> {
        Ok(Vec::new())
    }
}

export!(Badge);

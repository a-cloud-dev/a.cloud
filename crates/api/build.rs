use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;

const CONTRACT: &str = "routes.toml";
const TABLES: [&str; 5] = ["pages", "visits", "http", "streams", "nextcloud"];

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={CONTRACT}");
    let contract: toml::Table = std::fs::read_to_string(CONTRACT)?.parse()?;
    let mut code = String::from("pub static ROUTES: &[Route] = &[\n");
    for table in TABLES {
        let entries = contract.get(table).and_then(toml::Value::as_table);
        for (key, entry) in entries.into_iter().flatten() {
            let (method, path) = key.split_once(' ').ok_or(format!("{key}: no method"))?;
            let trail = entry
                .get("trail")
                .map_or(Ok("None".to_owned()), |trail| words(key, trail))?;
            writeln!(
                code,
                "Route {{ table: {table:?}, method: {method:?}, path: {path:?}, trail: {trail} }},"
            )?;
        }
    }
    code.push_str("];\n");
    let out = std::env::var("OUT_DIR")?;
    std::fs::write(Path::new(&out).join("routes.rs"), code)?;

    Ok(())
}

fn words(key: &str, trail: &toml::Value) -> Result<String, String> {
    let word = |name: &str| trail.get(name).and_then(toml::Value::as_str);
    let said = match (word("action"), word("object"), word("by"), word("none")) {
        (Some(action), Some(object), None, None) => {
            format!("ByRoute {{ action: {action:?}, object: {object:?} }}")
        }
        (Some(action), object, Some("core"), None) => {
            format!("ByCore {{ action: {action:?}, refused_on: {object:?} }}")
        }
        (Some(action), None, Some("handler"), None) => {
            format!("ByHandler {{ action: {action:?} }}")
        }
        (None, None, None, Some(why)) => format!("Nothing {{ why: {why:?} }}"),
        _ => {
            return Err(format!(
                "{key}: `trail` is {{ action, object }}, {{ action, by = \"core\" or \"handler\" }} or {{ none = \"why\" }}"
            ));
        }
    };

    Ok(format!("Some(Trail::{said})"))
}

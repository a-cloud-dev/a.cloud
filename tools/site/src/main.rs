mod apps;
mod built;
mod check;
mod code;
mod config;
mod docs;
mod error;
mod live;
mod markup;
mod output;
mod search;
mod site;
mod sources;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use error::{Error, Result};

const USAGE: &str = "usage: cargo xtask site [--sdk <folder>] [--plugins <folder>] [--offline] | --record <folder of built manifests>";
const RECORD: &str = "record";
const OFFLINE: &str = "--offline";

fn main() -> ExitCode {
    let (said, code) = match run() {
        Ok(said) => (said, ExitCode::SUCCESS),
        Err(cause) => (cause.to_string(), ExitCode::FAILURE),
    };
    match writeln!(std::io::stderr(), "{said}") {
        Ok(()) => code,
        Err(_) => ExitCode::FAILURE,
    }
}

fn run() -> Result<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root
        .canonicalize()
        .map_err(|cause| Error::about(root.display(), cause))?;
    let mut given = BTreeMap::new();
    let is_offline = std::env::args().any(|name| name == OFFLINE);
    let mut arguments = std::env::args().skip(1).filter(|name| name != OFFLINE);
    while let Some(name) = arguments.next() {
        let name = name
            .strip_prefix("--")
            .ok_or_else(|| Error::new(USAGE))?
            .to_owned();
        let folder = arguments.next().ok_or_else(|| Error::new(USAGE))?;
        given.insert(name, PathBuf::from(folder));
    }
    if let Some(folder) = given.remove(RECORD) {
        built::record(&root, &folder)?;
        return Ok("site/built.toml is written".to_owned());
    }
    site::build(&root, &given, is_offline)
}

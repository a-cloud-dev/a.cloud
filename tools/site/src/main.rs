mod apps;
mod check;
mod code;
mod config;
mod docs;
mod error;
mod live;
mod markup;
mod mentioned;
mod output;
mod registry;
mod search;
mod site;
mod sources;
mod store;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use error::{Error, Result};

const USAGE: &str = "usage: cargo xtask site [--sdk <folder>] [--registry <folder>] [--plugins <folder>] [--organisation <folder>] [--offline]";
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
    site::build(&root, &given, is_offline)
}

use std::path::Path;
use std::process::Command;

use super::{INDEX, SIGNATURE, bytes};
use crate::error::{Error, Result};

const LONGEST_WAIT: &str = "60";
const LARGEST_FILE: &str = "8388608";
const NEW: &str = ".new";

pub fn list(
    registry: &str,
    folder: &Path,
    verify: impl Fn(&[u8], &[u8]) -> Result<()>,
) -> Result<()> {
    let files = [INDEX, SIGNATURE];
    let wanted = files.map(|file| (file.to_owned(), format!("{file}{NEW}")));
    load(registry, folder, &wanted)?;
    let [list, signature] = files.map(|file| bytes(&folder.join(format!("{file}{NEW}"))));
    verify(&list?, &signature?)?;
    for file in files {
        std::fs::rename(folder.join(format!("{file}{NEW}")), folder.join(file))
            .map_err(|cause| Error::about(file, cause))?;
    }
    Ok(())
}

pub fn pictures(registry: &str, folder: &Path, places: &[String]) -> Result<()> {
    let wanted = places.iter().map(|place| (place.clone(), place.clone()));
    load(registry, folder, &wanted.collect::<Vec<_>>())
}

fn load(registry: &str, folder: &Path, wanted: &[(String, String)]) -> Result<()> {
    if wanted.is_empty() {
        return Ok(());
    }
    let mut curl = Command::new("curl");
    curl.args(["--silent", "--show-error", "--fail", "--fail-early"])
        .args(["--parallel", "--create-dirs", "--max-time", LONGEST_WAIT])
        .args(["--max-filesize", LARGEST_FILE]);
    for (from, to) in wanted {
        curl.arg("--output").arg(folder.join(to));
        curl.arg(format!("{registry}{from}"));
    }
    let answer = curl.output().map_err(|cause| Error::about("curl", cause))?;
    if answer.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&answer.stderr);
    let hint = "without a connection use --offline";
    Err(Error::about(registry, format!("{} ({hint})", said.trim())))
}

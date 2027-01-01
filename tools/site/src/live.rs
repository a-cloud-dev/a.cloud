use std::process::Command;

use crate::error::{Error, Result};

const LATEST: &str = "/releases/latest";
const TAG: &str = "/releases/tag/v";
const LONGEST_WAIT: &str = "30";
const MOVED: &str = "302";

pub fn version(repository: &str) -> Result<String> {
    let address = format!("{repository}{LATEST}");
    let answer = Command::new("curl")
        .args(["--silent", "--show-error", "--max-time", LONGEST_WAIT])
        .args(["--output", "/dev/null"])
        .args(["--write-out", "%{http_code} %{redirect_url}", &address])
        .output()
        .map_err(|cause| Error::about("curl", cause))?;
    if !answer.status.success() {
        let said = String::from_utf8_lossy(&answer.stderr);
        let hint = "without a connection use --offline";
        return Err(Error::about(address, format!("{} ({hint})", said.trim())));
    }
    let said = String::from_utf8_lossy(&answer.stdout);
    let (status, leads_to) = said.split_once(' ').unwrap_or_default();
    match leads_to.rsplit_once(TAG) {
        Some((_, version)) if status == MOVED && !version.is_empty() => Ok(version.to_owned()),
        _ => Err(Error::about(address, "names no release")),
    }
}

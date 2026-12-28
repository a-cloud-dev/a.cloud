use std::collections::BTreeSet;
use std::process::Command;

use serde::Deserialize;

use crate::error::{Error, Result};

const LATEST: &str = "/releases/latest";
const TAG: &str = "/releases/tag/v";
const LONGEST_WAIT: &str = "30";
const FOUND: &str = "200";
const MOVED: &str = "302";
const MISSING: &str = "404";

#[derive(Deserialize)]
struct Index {
    packages: Vec<Listed>,
}

#[derive(Deserialize)]
struct Listed {
    id: String,
}

struct Answer {
    body: String,
    status: String,
    leads_to: String,
}

pub fn version(repository: &str) -> Result<String> {
    let address = format!("{repository}{LATEST}");
    let answer = ask(&address)?;
    let version = answer.leads_to.rsplit_once(TAG).map(|(_, version)| version);
    match version {
        Some(version) if answer.status == MOVED && !version.is_empty() => Ok(version.to_owned()),
        _ => Err(Error::about(address, "names no release")),
    }
}

pub fn listed(registry: Option<&str>) -> Result<BTreeSet<String>> {
    let Some(address) = registry else {
        return Ok(BTreeSet::new());
    };
    let answer = ask(address)?;
    match answer.status.as_str() {
        FOUND => {
            let index: Index =
                serde_json::from_str(&answer.body).map_err(|cause| Error::about(address, cause))?;
            Ok(index.packages.into_iter().map(|one| one.id).collect())
        }
        MISSING => Ok(BTreeSet::new()),
        other => Err(Error::about(address, format!("answers {other}"))),
    }
}

fn ask(address: &str) -> Result<Answer> {
    let answer = Command::new("curl")
        .args(["--silent", "--show-error", "--max-time", LONGEST_WAIT])
        .args(["--write-out", "\n%{http_code} %{redirect_url}", address])
        .output()
        .map_err(|cause| Error::about("curl", cause))?;
    if !answer.status.success() {
        let said = String::from_utf8_lossy(&answer.stderr);
        let hint = "without a connection use --offline";
        return Err(Error::about(address, format!("{} ({hint})", said.trim())));
    }
    let said = String::from_utf8_lossy(&answer.stdout);
    let (body, end) = said.rsplit_once('\n').unwrap_or_default();
    let (status, leads_to) = end.split_once(' ').unwrap_or((end, ""));
    Ok(Answer {
        body: body.to_owned(),
        status: status.to_owned(),
        leads_to: leads_to.to_owned(),
    })
}

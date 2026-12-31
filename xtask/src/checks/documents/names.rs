use std::collections::BTreeSet;

use super::page::{Page, pattern};
use crate::cli;
use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;

const SETTINGS: &str = "server/src";
const CODE: [&str; 10] = [
    "rs", "yml", "yaml", "sh", "ts", "tsx", "js", "mjs", "py", "toml",
];
const NAME: &str = r"\b(?:ACLOUD|APP)_[A-Z0-9]+(?:_[A-Z0-9]+)*\b";
const DECLARED: &str = r#"#\[env\("([A-Z0-9_]+)""#;
const COMMAND: &str = r"\bcargo xtask ([a-z][a-z-]*)";
const VERSION: &str =
    r"(?:\ba\.cloud(?:-db)?[ :]v?|\bACLOUD_VERSION=v?|--branch v)([0-9]+\.[0-9]+\.[0-9]+)\b";
const RAISED: &str = "x-release-please-start-version";
const RAISED_END: &str = "x-release-please-end";

const OF_THE_SDK: [&str; 1] = ["ACLOUD_SOURCE"];

const NAME_FIX: &str = "write the name the code reads, or take the sentence out.";
const DECLARED_FIX: &str =
    "say in docs/install.md, or on the page it belongs to, what it does and what holds without it.";
const VERSION_FIX: &str = "say what holds now and leave the version out. If it matters from when it holds, write `since`. A command to copy belongs between the marks x-release-please-start-version and x-release-please-end.";

pub fn commands(pages: &[Page], findings: &mut Findings) -> Result<()> {
    let command = pattern(COMMAND)?;
    let known: BTreeSet<&str> = names(&command, cli::USAGE).map(|(_, name)| name).collect();
    for page in pages {
        for (offset, name) in names(&command, &page.file.text) {
            if !known.contains(name) {
                let problem = format!("there is no command `cargo xtask {name}`");
                findings.at(&page.file, offset, problem, fix_of(&known));
            }
        }
    }
    Ok(())
}

pub fn settings(repo: &Repo, pages: &[Page], findings: &mut Findings) -> Result<()> {
    let setting = pattern(NAME)?;
    let code = repo.own_files("", &CODE)?;
    let known: BTreeSet<&str> = code
        .iter()
        .flat_map(|file| setting.find_iter(&file.text).map(|name| name.as_str()))
        .chain(OF_THE_SDK)
        .collect();
    for page in pages {
        for name in setting.find_iter(&page.file.text) {
            if !known.contains(name.as_str()) {
                let problem = format!("nothing reads the setting `{}`", name.as_str());
                findings.at(&page.file, name.start(), problem, NAME_FIX);
            }
        }
    }
    let declared = pattern(DECLARED)?;
    for file in code.iter().filter(|file| is_server(&file.rel)) {
        for (offset, name) in names(&declared, &file.text) {
            if !is_documented(pages, name)? {
                let problem = format!("no document says what the setting `{name}` does");
                findings.at(file, offset, problem, DECLARED_FIX);
            }
        }
    }
    Ok(())
}

pub fn versions(pages: &[Page], findings: &mut Findings) -> Result<()> {
    let version = pattern(VERSION)?;
    for page in pages {
        let mut is_raised = false;
        for (index, line) in page.file.text.lines().enumerate() {
            is_raised = line.contains(RAISED) || is_raised && !line.contains(RAISED_END);
            if is_raised || line.contains("since") {
                continue;
            }
            for (_, number) in names(&version, line) {
                let problem = format!("this names a.cloud {number} and will be old soon");
                findings.add(&page.file.rel, index + 1, problem, VERSION_FIX);
            }
        }
    }
    Ok(())
}

fn names<'a>(pattern: &regex::Regex, text: &'a str) -> impl Iterator<Item = (usize, &'a str)> {
    let found: Vec<_> = pattern
        .captures_iter(text)
        .filter_map(|found| found.get(1))
        .map(|name| (name.start(), name.as_str()))
        .collect();
    found.into_iter()
}

fn fix_of(known: &BTreeSet<&str>) -> String {
    let all: Vec<&str> = known.iter().copied().collect();
    format!("write one of {}.", all.join(", "))
}

fn is_server(name: &str) -> bool {
    name.strip_prefix(SETTINGS)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn is_documented(pages: &[Page], name: &str) -> Result<bool> {
    let whole = pattern(&format!(r"\b{name}\b"))?;
    Ok(pages.iter().any(|page| whole.is_match(&page.file.text)))
}

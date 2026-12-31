mod names;
mod page;
mod places;
#[cfg(test)]
mod tests;

use page::{Page, Patterns};

use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;

const AT_THE_TOP: [&str; 3] = ["AGENTS.md", "CONTRIBUTING.md", "README.md"];
const FOLDERS: [&str; 3] = ["conformance/", "deploy/", "docs/"];

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let mut files = repo.own_files("", &["md"])?;
    files.retain(|file| is_document(&file.rel));
    let pages: Vec<Page> = files.into_iter().map(Page::new).collect();
    findings.scanned = pages.len();
    if !repo.file_exists(places::INDEX) {
        findings.skip(format!("{} does not exist", places::INDEX));
        return Ok(findings);
    }
    places::check(repo, &pages, &Patterns::new()?, &mut findings);
    let pages: Vec<Page> = pages.into_iter().filter(|page| !page.is_note()).collect();
    names::commands(&pages, &mut findings)?;
    names::settings(repo, &pages, &mut findings)?;
    names::versions(&pages, &mut findings)?;
    Ok(findings)
}

fn is_document(name: &str) -> bool {
    let is_in_a_folder = FOLDERS.iter().any(|folder| name.starts_with(folder));
    is_in_a_folder || AT_THE_TOP.contains(&name)
}

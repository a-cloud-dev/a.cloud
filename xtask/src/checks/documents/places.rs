use std::collections::BTreeSet;

use super::page::{Page, Patterns};
use crate::git;
use crate::repo::Repo;
use crate::report::Findings;

pub const INDEX: &str = "docs/README.md";
const DOCS: &str = "docs/";
const LINK_FIX: &str = "write where it is now, seen from this file, or take the link out.";
const PATH_FIX: &str = "write where it is now, or take the sentence out if it no longer holds.";
const INDEX_FIX: &str = "add a line with a link to docs/README.md or to a page it leads to.";

pub fn check(repo: &Repo, pages: &[Page], patterns: &Patterns, findings: &mut Findings) {
    for page in pages {
        for (offset, to) in patterns.links(page) {
            if let Some(problem) = broken(repo, pages, page, to) {
                findings.at(&page.file, offset, problem, LINK_FIX);
            }
        }
        if page.is_note() {
            continue;
        }
        for (offset, path) in patterns.spans(page) {
            if is_path_of(repo, path) && !exists(repo, path) && !git::ignores(repo.root(), path) {
                let problem = format!("`{path}` does not exist");
                findings.at(&page.file, offset, problem, PATH_FIX);
            }
        }
    }
    let reached = reached(repo, pages, patterns);
    for page in pages {
        let name = page.file.rel.as_str();
        let is_listed = reached.iter().any(|place| leads_to(place, name));
        if name.starts_with(DOCS) && !is_listed {
            let problem = "no way leads from docs/README.md to this page";
            findings.at(&page.file, 0, problem, INDEX_FIX);
        }
    }
}

fn broken(repo: &Repo, pages: &[Page], page: &Page, to: &str) -> Option<String> {
    let (path, anchor) = to.split_once('#').unwrap_or((to, ""));
    let place = resolved(&page.file.rel, path);
    let Some(place) = place.filter(|place| exists(repo, place)) else {
        return Some(format!("the link to `{to}` leads nowhere"));
    };
    let target = pages.iter().find(|page| page.file.rel == place)?;
    let is_there = anchor.is_empty() || target.has_heading(anchor);
    (!is_there).then(|| format!("{place} has no heading for `#{anchor}`"))
}

fn exists(repo: &Repo, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    path.is_empty() || repo.file_exists(path) || repo.dir_exists(path)
}

fn is_path_of(repo: &Repo, text: &str) -> bool {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "_-./".contains(letter);
    let Some((first, rest)) = text.split_once('/') else {
        return false;
    };
    !first.is_empty() && !rest.is_empty() && text.chars().all(is_plain) && repo.dir_exists(first)
}

fn resolved(from: &str, path: &str) -> Option<String> {
    if path.is_empty() {
        return Some(from.to_owned());
    }
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    let steps = folder.split('/').chain(path.split('/'));
    let mut place: Vec<&str> = Vec::new();
    for step in steps {
        match step {
            "" | "." => {}
            ".." => {
                place.pop()?;
            }
            name => place.push(name),
        }
    }
    Some(place.join("/"))
}

fn reached(repo: &Repo, pages: &[Page], patterns: &Patterns) -> BTreeSet<String> {
    let mut found = BTreeSet::from([INDEX.to_owned()]);
    let mut waiting = vec![INDEX.to_owned()];
    while let Some(name) = waiting.pop() {
        let Some(page) = pages.iter().find(|page| page.file.rel == name) else {
            continue;
        };
        for (_, to) in patterns.links(page) {
            let path = to.split('#').next().unwrap_or(to);
            let place = resolved(&name, path).filter(|place| exists(repo, place));
            if let Some(place) = place
                && found.insert(place.clone())
            {
                waiting.push(place);
            }
        }
    }
    found
}

fn leads_to(place: &str, page: &str) -> bool {
    page.strip_prefix(place)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

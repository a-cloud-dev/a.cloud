use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::error::{Error, Result, read};

const LEADING: [&str; 2] = ["href", "src"];
const POINTING: [&str; 5] = [
    "popovertarget",
    "aria-controls",
    "aria-labelledby",
    "aria-describedby",
    "for",
];
const PAGE: &str = "index.html";

struct Written {
    ids: BTreeSet<String>,
    links: Vec<String>,
    points: Vec<String>,
}

pub fn links(folder: &Path, base: &str) -> Result<usize> {
    let mut files = Vec::new();
    collect(folder, "", &mut files)?;
    let mut pages = BTreeMap::new();
    for file in files.iter().filter(|file| file.ends_with(".html")) {
        pages.insert(file.clone(), written(&read(&folder.join(file))?));
    }
    let known: BTreeSet<&String> = files.iter().collect();
    let mut problems = Vec::new();
    for (file, page) in &pages {
        for id in &page.points {
            if !page.ids.contains(id) {
                problems.push(format!("{file} points to #{id}, which is not there"));
            }
        }
        for link in &page.links {
            if let Some(cause) = wrong(link, file, base, &known, &pages) {
                problems.push(format!("{file}: {link} {cause}"));
            }
        }
    }
    Error::all(&problems)?;
    Ok(pages.len())
}

fn wrong(
    link: &str,
    file: &str,
    base: &str,
    known: &BTreeSet<&String>,
    pages: &BTreeMap<String, Written>,
) -> Option<&'static str> {
    if link.starts_with("https://") || link.starts_with("http://") || link.starts_with("mailto:") {
        return None;
    }
    let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
    let target = if path.is_empty() {
        file.to_owned()
    } else {
        let Some(below) = path.strip_prefix(base) else {
            return Some("does not begin with the base of the site");
        };
        if below.is_empty() || below.ends_with('/') {
            format!("{below}{PAGE}")
        } else {
            below.to_owned()
        }
    };
    if !known.contains(&target) {
        return Some("leads nowhere");
    }
    let is_there = |page: &Written| anchor.is_empty() || page.ids.contains(anchor);
    if pages.get(&target).is_some_and(|page| !is_there(page)) {
        return Some("leads to a place that is not on its page");
    }
    None
}

fn collect(folder: &Path, below: &str, files: &mut Vec<String>) -> Result<()> {
    let from = folder.join(below);
    let listed = std::fs::read_dir(&from).map_err(|cause| Error::about(from.display(), cause))?;
    for entry in listed {
        let entry = entry.map_err(|cause| Error::about(from.display(), cause))?;
        let name = format!("{below}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            collect(folder, &format!("{name}/"), files)?;
        } else {
            files.push(name);
        }
    }
    Ok(())
}

fn written(html: &str) -> Written {
    let mut found = Written {
        ids: BTreeSet::new(),
        links: Vec::new(),
        points: Vec::new(),
    };
    for tag in html
        .split('<')
        .skip(1)
        .filter_map(|tag| tag.split_once('>'))
    {
        for (name, value) in attributes(tag.0) {
            if name == "id" {
                found.ids.insert(value);
            } else if LEADING.contains(&name) {
                found.links.push(value);
            } else if POINTING.contains(&name) {
                found.points.push(value);
            }
        }
    }
    found
}

fn attributes(tag: &str) -> Vec<(&str, String)> {
    let mut found = Vec::new();
    let mut rest = tag;
    while let Some((before, after)) = rest.split_once("=\"") {
        let Some((value, next)) = after.split_once('"') else {
            break;
        };
        let name = before.rsplit(char::is_whitespace).next().unwrap_or(before);
        found.push((name, value.replace("&amp;", "&")));
        rest = next;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(files: &[(&str, &str)]) -> Result<usize> {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = folder.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        links(folder.path(), "/a/")
    }

    #[test]
    fn links_to_pages_places_and_files_are_followed() {
        let home =
            "<a href=\"/a/b/#c\">x</a><img src=\"/a/d.webp\"><a href=\"#e\">y</a><p id=\"e\">";
        let fine = [
            ("index.html", home),
            ("b/index.html", "<h2 id=\"c\">"),
            ("d.webp", ""),
        ];

        assert_eq!(checked(&fine).unwrap(), 2);
    }

    #[test]
    fn whatever_leads_nowhere_is_named() {
        for wrong in [
            "<a href=\"/a/none/\">",
            "<a href=\"#none\">",
            "<a href=\"none\">",
            "<img src=\"/a/none.webp\">",
            "<button popovertarget=\"none\">",
        ] {
            let said = checked(&[("index.html", wrong)]).unwrap_err().to_string();
            assert!(said.contains("none"), "{said}");
        }
    }
}

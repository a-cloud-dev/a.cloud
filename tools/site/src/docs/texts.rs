use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use super::entries;
use super::front::{self, Front};
use super::made;
use crate::config::{Entry, Menu};
use crate::error::{Error, Result, read};
use crate::markup::{Heading, headings};
use crate::sources::{Source, Sources};

const FOLDERS: [(&str, &str); 2] = [("core", "docs"), ("sdk", "guide")];
const ENDING: &str = "md";

pub struct Text {
    pub source: String,
    pub file: String,
    pub front: Front,
    pub body: String,
    pub headings: Vec<Heading>,
    cuts: Vec<usize>,
}

impl Text {
    pub fn pieces_of(&self, entry: &Entry) -> Result<Vec<Range<usize>>> {
        if entry.starts.is_empty() {
            return Ok(std::iter::once(0..self.body.len()).collect());
        }
        let starts = entry.starts.iter().map(|name| self.place(name));
        let pieces = starts.map(|start| {
            let start = start?;
            let next = self.cuts.iter().find(|cut| **cut > start);
            Ok(start..next.copied().unwrap_or(self.body.len()))
        });
        pieces.collect()
    }

    pub fn headings_in(&self, range: &Range<usize>) -> &[Heading] {
        let from = self.headings.partition_point(|one| one.start < range.start);
        let to = self.headings.partition_point(|one| one.start < range.end);
        &self.headings[from..to]
    }

    fn place(&self, name: &str) -> Result<usize> {
        let found = self.headings.iter().find(|heading| heading.text == name);
        found
            .map(|heading| heading.start)
            .ok_or_else(|| Error::new(format!("{} has no heading “{name}”", self.file)))
    }
}

pub fn texts(menu: &Menu, sources: &Sources) -> Result<BTreeMap<String, Text>> {
    let mut wanted: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    for (_, entry) in entries(menu) {
        wanted.entry(entry.from.clone()).or_default().push(entry);
    }
    let mut problems = forgotten(menu, sources, &wanted)?;
    let mut found = BTreeMap::new();
    for (from, entries) in &wanted {
        match text(from, entries, sources) {
            Ok(text) => {
                found.insert(from.clone(), text);
            }
            Err(cause) => problems.push(format!("site/menu.toml, {from}: {cause}")),
        }
    }
    Error::all(&problems)?;
    Ok(found)
}

fn text(from: &str, entries: &[&Entry], sources: &Sources) -> Result<Text> {
    let (name, file) = from
        .split_once(':')
        .ok_or_else(|| Error::new("write source:file"))?;
    let source: &Source = sources
        .get(name)
        .ok_or_else(|| Error::about("no source is called", name))?;
    let whole = match made::text(sources, name, file)? {
        Some(made) => made,
        None => read(&source.root.join(file))?,
    };
    let (front, body) = front::split(&whole)?;
    let mut text = Text {
        source: name.to_owned(),
        file: file.to_owned(),
        front,
        headings: headings(body),
        body: body.to_owned(),
        cuts: Vec::new(),
    };
    let names: Vec<&String> = entries.iter().flat_map(|entry| &entry.starts).collect();
    let places: Result<BTreeSet<usize>> = names.iter().map(|name| text.place(name)).collect();
    text.cuts = places?.into_iter().collect();
    let is_whole = names.is_empty() && entries.len() == 1;
    let is_covered = text.cuts.len() == names.len()
        && entries.iter().all(|entry| !entry.starts.is_empty())
        && text.cuts.first() == text.headings.first().map(|heading| &heading.start);
    if !is_whole && !is_covered {
        return Err(Error::new(
            "its pages do not take every part of the text exactly once, beginning with its first heading",
        ));
    }
    Ok(text)
}

fn forgotten(
    menu: &Menu,
    sources: &Sources,
    wanted: &BTreeMap<String, Vec<&Entry>>,
) -> Result<Vec<String>> {
    let mut all = Vec::new();
    for (name, folder) in FOLDERS {
        if let Some(source) = sources.get(name) {
            let mut files = Vec::new();
            listed(&source.root, folder, &mut files)?;
            all.extend(files.into_iter().map(|file| format!("{name}:{file}")));
        }
    }
    let is_left_out = |file: &String| {
        menu.left_out
            .keys()
            .any(|known| file == known || known.ends_with('/') && file.starts_with(known))
    };
    Ok(all
        .into_iter()
        .filter(|file| !wanted.contains_key(file) && !is_left_out(file))
        .map(|file| format!("{file} is in no menu of site/menu.toml"))
        .collect())
}

fn listed(root: &Path, folder: &str, files: &mut Vec<String>) -> Result<()> {
    let from = root.join(folder);
    let entries = std::fs::read_dir(&from).map_err(|cause| Error::about(from.display(), cause))?;
    for entry in entries {
        let path = entry
            .map_err(|cause| Error::about(from.display(), cause))?
            .path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let below = format!("{folder}/{name}");
        if path.is_dir() {
            listed(root, &below, files)?;
        } else if path.extension().is_some_and(|ending| ending == ENDING) {
            files.push(below);
        }
    }
    Ok(())
}

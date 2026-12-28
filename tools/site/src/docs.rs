mod front;
mod links;
mod made;
mod texts;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::{Config, Entry, Menu};
use crate::error::{Error, Result};
use crate::markup::{self, Found, Mark, Piece};
use crate::output::Output;
use crate::sources::Sources;
use links::{Linker, Places};
use texts::{Text, texts};

const LONGEST_DESCRIPTION: usize = 160;

#[derive(Clone, Serialize)]
pub struct Way {
    pub title: String,
    pub url: String,
}

#[derive(Serialize)]
pub struct Page {
    pub title: String,
    pub url: String,
    pub path: String,
    pub part: String,
    pub description: String,
    pub html: String,
    pub marks: Vec<Mark>,
    pub source: String,
    pub app: Option<String>,
    pub lead: Option<String>,
    #[serde(skip)]
    pub found: Vec<Found>,
}

pub struct Reader<'a> {
    pub config: &'a Config,
    pub sources: &'a Sources,
    pub output: &'a Output,
}

impl Reader<'_> {
    pub fn pages(&self) -> Result<Vec<Page>> {
        let texts = texts(&self.config.menu, self.sources)?;
        let places = Places::new(&self.config.menu, &texts, &self.config.settings.base)?;
        let mut problems = Vec::new();
        let mut pages = Vec::new();
        for (part, entry) in entries(&self.config.menu) {
            match self.page(part, entry, &texts, &places) {
                Ok(page) => pages.push(page),
                Err(cause) => problems.push(format!("{} ({}): {cause}", entry.path, entry.from)),
            }
        }
        Error::all(&problems)?;
        Ok(pages)
    }

    fn page(
        &self,
        part: &str,
        entry: &Entry,
        texts: &BTreeMap<String, Text>,
        places: &Places,
    ) -> Result<Page> {
        let text = &texts[&entry.from];
        let title = title_of(entry, text)?;
        let pieces: Vec<Piece<'_>> = text
            .pieces_of(entry)?
            .into_iter()
            .map(|range| {
                let headings = text.headings_in(&range);
                let is_first_title = headings
                    .first()
                    .is_some_and(|first| entry.starts.is_empty() || first.text == title);
                let top = headings.first().map_or(2, |first| first.level);
                Piece {
                    text: &text.body[range],
                    headings,
                    up: top.saturating_sub(if is_first_title { 1 } else { 2 }),
                    is_first_title,
                }
            })
            .collect();
        let mut linker = Linker::new(self, entry, text, places);
        let shown = markup::page(&pieces, &mut linker)?;
        linker.finish()?;
        let description = text.front.description.clone().or(entry.lead.clone());
        Ok(Page {
            url: format!("{}docs/{part}/{}/", self.config.settings.base, entry.path),
            path: format!("docs/{part}/{}/", entry.path),
            part: part.to_owned(),
            description: description.unwrap_or_else(|| shortened(&shown.found)),
            title,
            html: shown.html,
            marks: shown.marks,
            source: self.sources[&text.source].address_of(&text.file),
            app: text.front.app.clone(),
            lead: entry.lead.clone(),
            found: shown.found,
        })
    }
}

pub fn entries(menu: &Menu) -> impl Iterator<Item = (&str, &Entry)> {
    menu.part.iter().flat_map(|part| {
        let pages = part.group.iter().flat_map(|group| &group.page);
        pages.map(|entry| (part.id.as_str(), entry))
    })
}

fn title_of(entry: &Entry, text: &Text) -> Result<String> {
    let first = entry.starts.first().cloned();
    let own = || text.headings.first().map(|heading| heading.text.clone());
    entry
        .title
        .clone()
        .or(first)
        .or_else(own)
        .ok_or_else(|| Error::new("the text has no heading"))
}

fn shortened(found: &[Found]) -> String {
    let said = found.first().map_or("", |found| found.text.trim());
    if said.chars().count() <= LONGEST_DESCRIPTION {
        return said.to_owned();
    }
    let cut: String = said.chars().take(LONGEST_DESCRIPTION).collect();
    let whole = cut
        .rfind(". ")
        .map(|at| cut[..=at].to_owned())
        .or_else(|| cut.rsplit_once(' ').map(|(kept, _)| format!("{kept}…")));
    whole.unwrap_or(cut)
}

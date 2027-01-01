mod described;
mod rights;

use serde::Serialize;

use crate::config::Config;
use crate::error::Result;
use crate::output::{Output, Picture};
use crate::registry::{Entry, Registry, Translated};
use described::Block;
pub use rights::{Group, Known, known};

const WIDELY_READ: &str = "en";
const NOT_OUT_YET: &str = "next";
const CODE: &str = "https://github.com/";
const PACKAGES: &str = "/releases/download/";

#[derive(Serialize)]
pub struct Release {
    version: String,
    date: String,
    entries: Vec<String>,
}

#[derive(Serialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub url: String,
    pub category: String,
    pub icon: Picture,
    pub pictures: Vec<Picture>,
    description: Vec<Block>,
    pub version: String,
    releases: Vec<Release>,
    rights: Vec<Group>,
    source: Option<String>,
}

impl App {
    pub fn blank(config: &Config) -> Result<Self> {
        let nothing = String::new;
        Ok(Self {
            id: nothing(),
            name: nothing(),
            summary: nothing(),
            url: nothing(),
            category: nothing(),
            icon: Picture::blank(),
            pictures: vec![Picture::blank()],
            description: vec![Block::Text(nothing()), Block::List(vec![nothing()])],
            version: nothing(),
            releases: (0..2)
                .map(|_| Release {
                    version: nothing(),
                    date: nothing(),
                    entries: vec![nothing()],
                })
                .collect(),
            rights: rights::blank(config)?,
            source: Some(nothing()),
        })
    }
}

pub fn read(registry: &Registry, config: &Config, output: &Output) -> Result<Vec<App>> {
    let entries = registry.entries.iter();
    entries
        .map(|entry| app(registry, entry, config, output))
        .collect()
}

fn app(registry: &Registry, entry: &Entry, config: &Config, output: &Output) -> Result<App> {
    let id = &entry.id;
    let language = &config.settings.language;
    let name = said(&entry.names, language);
    let picture = |file: &str, alt: &str| {
        let from = registry.picture(entry, file)?;
        output.picture(&from, &format!("pictures/{id}/{file}"), alt)
    };
    let pictures = entry.screenshots.iter().map(|shot| {
        let alt = said(&shot.alt, language);
        picture(&shot.file, if alt.is_empty() { &name } else { &alt })
    });
    let releases = entry
        .changelog
        .iter()
        .filter(|change| change.version != NOT_OUT_YET)
        .map(|change| {
            let entries = change.entries.get(language);
            let entries = entries.or_else(|| change.entries.get(WIDELY_READ));
            Release {
                version: clean(&change.version),
                date: clean(&change.date),
                entries: entries
                    .into_iter()
                    .flatten()
                    .map(|one| clean(one))
                    .collect(),
            }
        });
    Ok(App {
        summary: said(&entry.summaries, language),
        url: format!("{}apps/{id}/", config.settings.base),
        category: entry.category.clone(),
        icon: picture(&entry.icon, "")?,
        pictures: pictures.collect::<Result<_>>()?,
        description: described::blocks(&said(&entry.descriptions, language)),
        version: entry.version.clone(),
        releases: releases.collect(),
        rights: rights::of(entry, config)?,
        source: source(&entry.download_url),
        id: id.clone(),
        name,
    })
}

fn source(package: &str) -> Option<String> {
    let (repository, file) = package.strip_prefix(CODE)?.split_once(PACKAGES)?;
    let (tag, _) = file.split_once('/')?;
    let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || b"-_./".contains(&sign);
    let is_plain = [repository, tag]
        .iter()
        .all(|part| part.bytes().all(is_sign));
    is_plain.then(|| format!("{CODE}{repository}/tree/{tag}"))
}

fn said(text: &Translated, language: &str) -> String {
    let found = text.get(language).or_else(|| text.get(WIDELY_READ));
    found.map_or_else(String::new, |text| clean(text))
}

fn is_hidden(one: char) -> bool {
    let is_format = matches!(one,
        '\u{ad}' | '\u{61c}' | '\u{feff}'
        | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{e0000}'..='\u{e0fff}');
    is_format || (one.is_control() && one != '\n')
}

fn clean(text: &str) -> String {
    let seen: String = text.chars().filter(|one| !is_hidden(*one)).collect();
    seen.trim().to_owned()
}

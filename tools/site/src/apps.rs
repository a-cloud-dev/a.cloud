mod files;
mod rights;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::built::Built;
use crate::config::Config;
use crate::error::{Error, Result, read_toml};
use crate::markup::{self, Piece};
use crate::output::{Output, Picture};
use crate::sources::Source;
use files::{Listing, Package, Setup, Translated};
pub use rights::Group;

const WIDELY_READ: &str = "en";

#[derive(Serialize)]
pub struct Release {
    version: String,
    date: String,
    entries: Vec<String>,
}

#[derive(Serialize)]
pub struct Need {
    title: String,
    text: String,
    is_required: bool,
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
    description: String,
    pub version: String,
    pub is_listed: bool,
    releases: Vec<Release>,
    pub rights: Vec<Group>,
    needs: Vec<Need>,
    opens: Vec<String>,
    works_with: Vec<String>,
    source: String,
}

struct Reader<'a> {
    source: &'a Source,
    config: &'a Config,
    output: &'a Output,
    listed: &'a BTreeSet<String>,
}

pub fn read(
    source: &Source,
    built: &BTreeMap<String, Built>,
    config: &Config,
    output: &Output,
    listed: &BTreeSet<String>,
) -> Result<Vec<App>> {
    let reader = Reader {
        source,
        config,
        output,
        listed,
    };
    let mut apps = built
        .iter()
        .map(|(id, built)| reader.app(id, built))
        .collect::<Result<Vec<_>>>()?;
    let names: BTreeMap<String, String> = apps
        .iter()
        .map(|app| (app.id.clone(), app.name.clone()))
        .collect();
    for app in &mut apps {
        app.works_with
            .iter_mut()
            .for_each(|id| *id = names.get(id).cloned().unwrap_or_else(|| id.clone()));
    }
    Ok(apps)
}

impl Reader<'_> {
    fn app(&self, id: &str, built: &Built) -> Result<App> {
        let folder = self.source.root.join("plugins").join(id);
        let listing: Listing = read_toml(&folder.join("listing.toml"))?;
        let setup: Setup = read_toml(&folder.join("plugin.toml"))?;
        let package: Package = read_toml(&folder.join("Cargo.toml"))?;
        let version = package.package.version;
        if version != built.version {
            return Err(Error::new(format!(
                "site/built.toml knows what {id} {} may do, the app is at {version}: build it and run `cargo xtask site --record <folder of its manifests>`",
                built.version
            )));
        }
        let pictures = listing
            .screenshots
            .iter()
            .map(|shot| self.picture(id, &shot.file, self.said(&shot.alt)))
            .collect::<Result<Vec<_>>>()?;
        Ok(App {
            name: self.said(&listing.names).to_owned(),
            summary: self.said(&listing.summaries).to_owned(),
            url: format!("{}apps/{id}/", self.config.settings.base),
            icon: self.picture(id, &listing.icon, "")?,
            description: described(self.said(&listing.descriptions))?,
            releases: self.releases(&listing),
            rights: rights::of(built, &setup, self.config)?,
            needs: self.needs(&setup)?,
            opens: setup
                .opens
                .into_iter()
                .flat_map(|kind| kind.extensions)
                .collect(),
            works_with: built.works_with.clone(),
            source: self.source.address_of(&format!("plugins/{id}")),
            category: listing.category,
            is_listed: self.listed.contains(id),
            id: id.to_owned(),
            pictures,
            version,
        })
    }

    fn said<'a>(&self, text: &'a Translated) -> &'a str {
        said(text, &self.config.settings.language)
    }

    fn picture(&self, id: &str, file: &str, alt: &str) -> Result<Picture> {
        let name = file.rsplit('/').next().unwrap_or(file);
        let from = self.source.root.join("plugins").join(id).join(file);
        self.output
            .picture(&from, &format!("pictures/{id}/{name}"), alt)
    }

    fn releases(&self, listing: &Listing) -> Vec<Release> {
        let language = &self.config.settings.language;
        listing
            .changelog
            .iter()
            .map(|change| Release {
                version: change.version.clone(),
                date: change.date.clone(),
                entries: change
                    .entries
                    .get(language)
                    .or_else(|| change.entries.get(WIDELY_READ))
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect()
    }

    fn needs(&self, setup: &Setup) -> Result<Vec<Need>> {
        let server_title = self.config.word("app_server")?;
        let settings = setup.settings.values().map(|setting| Need {
            title: self.said(&setting.name).to_owned(),
            text: self.said(&setting.hint).to_owned(),
            is_required: setting.required,
        });
        let servers = setup.servers.values().map(|server| Need {
            title: server_title.clone(),
            text: self.said(&server.why).to_owned(),
            is_required: false,
        });
        Ok(settings.chain(servers).collect())
    }
}

fn said<'a>(text: &'a Translated, language: &str) -> &'a str {
    text.get(language)
        .or_else(|| text.get(WIDELY_READ))
        .map_or("", |text| text.trim())
}

struct NoLinks;

impl markup::Rules for NoLinks {
    fn link(&mut self, to: &str) -> Result<String> {
        Err(Error::about("a listing has a link", to))
    }

    fn picture(&mut self, from: &str, _: &str) -> Result<String> {
        Err(Error::about("a listing has a picture in its text", from))
    }

    fn beside(&mut self, _: &str) -> Result<String> {
        Ok(String::new())
    }
}

fn described(text: &str) -> Result<String> {
    let piece = Piece {
        text,
        headings: &[],
        up: 0,
        is_first_title: false,
    };
    Ok(markup::page(&[piece], &mut NoLinks)?.html)
}

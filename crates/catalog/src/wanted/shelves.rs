use std::collections::BTreeMap;
use std::fmt::Display;

use acloud_api::WantedApp;
use acloud_apps::index_age::refuse_outdated;
use acloud_apps::withdrawals::in_effect;
use acloud_apps::{ComponentError, PluginRegistry, registries};
use acloud_people::By;
use acloud_people::managers::Ability;
use acloud_plugins::{FetchIndexResult, PluginManifest, RegistryIndex, RegistryPackageEntry};

use super::PlanError;
use super::found::{Candidate, sources, stored, unpacked, wrong};
use crate::At;
use crate::admission::PackageError;
use crate::choice::Offered;
use crate::newest::best_of;
use crate::package::{Package, fetch};
use crate::standing::Standing;
use crate::sync::changes_of;
use crate::token::client_for;

pub(super) struct Shelves<'a> {
    at: &'a At<'a>,
    sources: &'a BTreeMap<String, PluginRegistry>,
    tells_why: bool,
    read: BTreeMap<String, RegistryIndex>,
    skipped: Vec<String>,
}

fn lists(index: &RegistryIndex, app: &str) -> bool {
    index.packages.iter().any(|entry| entry.id == app)
        || index.withdrawn.iter().any(|entry| entry.id == app)
}

fn chosen<'a>(
    index: &'a RegistryIndex,
    source: &str,
    (id, version): (&str, Option<&str>),
) -> Result<&'a RegistryPackageEntry, PlanError> {
    let is_withdrawn = |version: &str| index.withdrawn.iter().any(|one| one.covers(id, version));
    let every = || index.packages.iter().filter(|entry| entry.id == id);
    let mut usable = every().filter(|entry| !is_withdrawn(&entry.version));
    let found = match version {
        Some(version) => usable.clone().find(|entry| entry.version == version),
        None => best_of(every(), None, |entry| !is_withdrawn(&entry.version)),
    };
    if let Some(found) = found {
        return Ok(found);
    }
    let mut all = every().map(|entry| entry.version.as_str());
    let missed = version.or_else(|| all.find(|version| is_withdrawn(version)));
    Err(wrong(match missed {
        Some(missed) if is_withdrawn(missed) => {
            format!("The source {source} withdrew {id} {missed}. Take another version.")
        }
        Some(missed) if usable.next().is_some() => {
            let there: Vec<&str> = every()
                .rev()
                .map(|entry| entry.version.as_str())
                .filter(|version| !is_withdrawn(version))
                .collect();
            format!(
                "{id} {missed} is in no source. There is: {}.",
                there.join(", ")
            )
        }
        _ => format!("No source has an app {id}."),
    }))
}

impl<'a> Shelves<'a> {
    pub(super) const fn new(
        at: &'a At<'a>,
        sources: &'a BTreeMap<String, PluginRegistry>,
        tells_why: bool,
    ) -> Self {
        Self {
            at,
            sources,
            tells_why,
            read: BTreeMap::new(),
            skipped: Vec::new(),
        }
    }

    pub(super) fn into_skipped(self) -> Vec<String> {
        self.skipped
    }

    fn unread(&self, what: &str, why: &dyn Display) -> PlanError {
        wrong(if self.tells_why {
            let why = why.to_string();
            format!("{what} cannot be read: {}.", why.trim_end_matches('.'))
        } else {
            format!("{what} cannot be read.")
        })
    }

    async fn package(&self, offered: &Offered) -> Result<Package, PlanError> {
        fetch(self.at, offered).await.map_err(|error| match error {
            PackageError::Package(why) => {
                let (app, source) = (&offered.entry.id, &offered.registry.id);
                self.unread(
                    &format!("The package of {app} from the source {source}"),
                    &why,
                )
            }
            other => other.into(),
        })
    }

    async fn index(&mut self, source: &PluginRegistry) -> Result<&RegistryIndex, PlanError> {
        if !self.read.contains_key(&source.id) {
            let what = format!("The source {}", source.id);
            let client = client_for(self.at, (&source.id, &source.url))
                .await
                .map_err(|why| self.unread(&what, &why))?;
            let answer = client
                .fetch_index_if_changed(&source.url, &source.public_key_ed25519, None)
                .await
                .map_err(|why| self.unread(&what, &why))?;
            let index = match answer {
                FetchIndexResult::Updated { index, .. } => index,
                FetchIndexResult::NotModified => RegistryIndex::default(),
            };
            let mut connection = self.at.db.connection().await?;
            match refuse_outdated(&mut connection, &source.id, index.generated_at).await {
                Err(ComponentError::Core(error)) => return Err(error.into()),
                judged => judged.map_err(|why| self.unread(&what, &why))?,
            }
            let (sound, problems) = index.checked();
            if self.tells_why {
                let told = problems.iter().map(|why| format!("{what} lists {why}."));
                self.skipped.extend(told);
            }
            self.read.insert(source.id.clone(), sound);
        }
        Ok(&self.read[&source.id])
    }

    async fn only_source(&mut self, id: &str) -> Result<&'a PluginRegistry, PlanError> {
        let mut listing = Vec::new();
        for source in self.sources.values() {
            let index = match self.index(source).await {
                Err(PlanError::Wrong(mut told)) => {
                    told.push(format!(
                        "If {id} comes from another source, name that one with source."
                    ));
                    return Err(PlanError::Wrong(told));
                }
                read => read?,
            };
            if lists(index, id) {
                listing.push(source);
            }
        }
        match listing.as_slice() {
            [] => Err(wrong(format!("No source has an app {id}."))),
            [only] => Ok(only),
            several => {
                let names: Vec<&str> = several.iter().map(|one| one.id.as_str()).collect();
                Err(wrong(format!(
                    "Several sources list {id}: {}. Name one with source.",
                    names.join(", ")
                )))
            }
        }
    }

    async fn offered(
        &mut self,
        (id, version): (&str, Option<&str>),
        named: Option<&str>,
    ) -> Result<Offered, PlanError> {
        let source = match named {
            Some(name) => self
                .sources
                .get(name)
                .ok_or_else(|| wrong(format!("There is no source {name} for {id}.")))?,
            None => self.only_source(id).await?,
        };
        let index = self.index(source).await?;
        let entry = chosen(index, &source.id, (id, version))?;
        Ok(Offered {
            registry: source.clone(),
            entry: entry.clone(),
            key_changes: changes_of(&index.key_changes, id),
        })
    }

    async fn require_startable(&self, id: &str) -> Result<(), PlanError> {
        let mut connection = self.at.db.connection().await?;
        match in_effect(&mut connection, id).await? {
            Some(found) if found.stops && !found.is_overruled => Err(wrong(format!(
                "The source of {id} withdrew version {}. Take another version.",
                found.version
            ))),
            _ => Ok(()),
        }
    }

    pub(super) async fn candidate(
        &mut self,
        standing: &Standing,
        (id, wanted): (&str, &WantedApp),
    ) -> Result<Candidate, PlanError> {
        let record = standing.app(id);
        let own = record.and_then(|found| found.source_registry_id.as_deref());
        let source = wanted.source.as_deref().or(own);
        if let Some(own) = own.filter(|own| source != Some(own)) {
            return Err(wrong(format!(
                "{id} came from the source {own} and only gets versions from there. \
                 Name {own} as its source or leave source out."
            )));
        }
        let active = standing.active().find(|row| row.plugin == id);
        if let Some(row) = active.filter(|row| row.version == wanted.version) {
            let is_off = record.is_none_or(|record| !record.enabled);
            if wanted.enabled && is_off {
                self.require_startable(id).await?;
            }
            return Ok(Candidate {
                source: own.map(str::to_owned),
                ..stored(row)?
            });
        }
        let offered = self.offered((id, Some(&wanted.version)), source).await?;
        let package = self.package(&offered).await?;
        unpacked(offered, package)
    }
}

pub async fn manifest_of(
    at: &At<'_>,
    by: &By<'_>,
    (id, version): (&str, Option<&str>),
) -> Result<PluginManifest, PlanError> {
    let mut tx = at.db.begin();
    let c = tx.conn().await?;
    let reach = by.managing(c, Ability::ReadApps).await?.reach;
    if reach.as_ref().is_some_and(|reach| !reach.reaches(id)) {
        return Err(acloud_base::Error::Forbidden.into());
    }
    let tells_why = reach.is_none_or(|reach| reach.may(Ability::WriteSources));
    let known = registries::list(c).await?;
    let standing = Standing::read(&mut tx).await?;
    drop(tx);
    let active = standing.active().find(|row| row.plugin == id);
    if let Some(row) = active.filter(|row| version.is_none_or(|version| row.version == version)) {
        return Ok(stored(row)?.manifest);
    }
    let found = sources(known, &BTreeMap::new()).map_err(PlanError::Wrong)?;
    let mut shelves = Shelves::new(at, &found.all, tells_why);
    let source = standing
        .app(id)
        .and_then(|found| found.source_registry_id.as_deref());
    let offered = shelves.offered((id, version), source).await?;
    Ok(shelves.package(&offered).await?.manifest)
}

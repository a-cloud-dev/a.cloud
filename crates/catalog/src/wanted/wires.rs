use std::collections::{BTreeMap, BTreeSet};

use acloud_apps::{ComponentEdge, InstalledComponent, shown_name_in};
use acloud_plugins::listing::localized;
use acloud_plugins::{ProvidesSection, unversioned};

use super::{Candidate, Now};
use crate::connections::offering;
use crate::standing::Standing;

pub(super) struct Provider<'a> {
    id: &'a str,
    digest: &'a str,
    exports: &'a [String],
    offers: BTreeMap<String, String>,
}

fn titles(sections: &[ProvidesSection]) -> BTreeMap<String, String> {
    let titles = sections.iter().map(|section| {
        let title = localized(&section.title, "en", "").to_owned();
        (section.interface.clone(), title)
    });
    titles.collect()
}

pub(super) fn offers_of(row: &InstalledComponent) -> BTreeMap<String, String> {
    let sections = row.manifest.get("provides").cloned().unwrap_or_default();
    titles(&serde_json::from_value::<Vec<ProvidesSection>>(sections).unwrap_or_default())
}

pub(super) fn providers<'a>(
    standing: &'a Standing,
    candidates: &'a [Candidate],
    gone: &BTreeSet<String>,
) -> Vec<Provider<'a>> {
    let replaced = |row: &InstalledComponent| candidates.iter().any(|one| one.id == row.plugin);
    let staying = standing.active();
    let staying = staying.filter(|row| !replaced(row) && !gone.contains(&row.plugin));
    let staying = staying.map(|row| Provider {
        id: &row.plugin,
        digest: &row.digest,
        exports: &row.exports,
        offers: offers_of(row),
    });
    let new = candidates.iter().map(|one| Provider {
        id: &one.id,
        digest: &one.digest,
        exports: &one.exports,
        offers: titles(&one.manifest.provides),
    });
    staying.chain(new).collect()
}

pub(super) struct Used {
    pub(super) edges: Vec<ComponentEdge>,
    pub(super) open: Vec<String>,
    pub(super) titles: BTreeMap<(String, String), String>,
}

pub(super) fn used(
    (candidate, now): (&Candidate, &Now),
    providers: &[Provider<'_>],
    wanted: &[String],
) -> Result<Used, Vec<String>> {
    let (app, version) = (&candidate.manifest.name, &candidate.manifest.version);
    let (mut edges, mut open, mut wrong) = (Vec::new(), BTreeSet::new(), Vec::new());
    let mut titles = BTreeMap::new();
    let sees = |id: &str| now.sees(&candidate.id, id);
    for import in &candidate.imports {
        let offering: Vec<&Provider<'_>> = providers
            .iter()
            .filter(|one| one.id != candidate.id)
            .filter(|one| offering(one.exports, &import.interface).is_some())
            .collect();
        let named: Vec<_> = offering
            .iter()
            .filter(|one| sees(one.id) && wanted.iter().any(|name| name == one.id))
            .collect();
        let seen: Vec<&str> = offering.iter().map(|one| one.id).collect();
        let seen: Vec<&str> = seen.into_iter().filter(|id| sees(id)).collect();
        let names = |all: &mut dyn Iterator<Item = &str>| all.collect::<Vec<_>>().join(", ");
        match named.as_slice() {
            [one] => {
                let interface = unversioned(&import.interface).to_owned();
                if let Some(title) = one.offers.get(&interface) {
                    titles.insert((interface, one.id.to_owned()), title.clone());
                }
                edges.push(edge(candidate, &import.interface, one));
            }
            [] if import.required && seen.is_empty() => {
                wrong.push(none_offers((app, version), &import.interface, now));
            }
            [] if import.required => wrong.push(format!(
                "{app} {version} needs one of these apps: {}. Add it to connections.",
                names(&mut seen.into_iter())
            )),
            [] => open.extend(seen.into_iter().map(str::to_owned)),
            several => wrong.push(format!(
                "{app} {version} uses only one of these apps: {}. Name one in connections.",
                names(&mut several.iter().map(|one| one.id))
            )),
        }
    }
    if wrong.is_empty() {
        let is_used = |name: &String| edges.iter().any(|edge| edge.provider == *name);
        let unused = wanted.iter().filter(|name| !is_used(name));
        wrong.extend(unused.map(|name| {
            let is_there = providers.iter().any(|one| one.id == name);
            not_used((app, version), name, sees(name).then_some(is_there))
        }));
    }
    if wrong.is_empty() {
        let open = open.into_iter().collect();
        Ok(Used {
            edges,
            open,
            titles,
        })
    } else {
        Err(wrong)
    }
}

fn edge(consumer: &Candidate, interface: &str, provider: &Provider<'_>) -> ComponentEdge {
    ComponentEdge {
        consumer: consumer.id.clone(),
        consumer_digest: consumer.digest.clone(),
        interface: interface.to_owned(),
        provider: provider.id.to_owned(),
        provider_digest: provider.digest.to_owned(),
    }
}

fn not_used((app, version): (&str, &str), name: &str, is_there: Option<bool>) -> String {
    match is_there {
        None => format!("{app} {version} cannot use {name}. Take it out of connections."),
        Some(true) => format!("{app} {version} does not use {name}. Take it out of connections."),
        Some(false) => {
            format!("{name} is not installed and not in the file, so {app} cannot use it.")
        }
    }
}

fn none_offers((app, version): (&str, &str), interface: &str, now: &Now) -> String {
    let needs = format!("{app} {version} needs an app that offers {interface}.");
    if now.reach.is_limited() {
        format!("{needs} This key reaches none, so an administrator has to connect one first.")
    } else {
        format!("{needs} None is installed or in the file.")
    }
}

pub(super) fn of_others(
    now: &Now,
    candidates: &[Candidate],
    gone: &BTreeSet<String>,
) -> Result<Vec<ComponentEdge>, Vec<String>> {
    let standing = &now.standing;
    let is_in_file = |app: &str| candidates.iter().any(|one| one.id == app);
    let (mut edges, mut wrong) = (Vec::new(), Vec::new());
    let others = standing.edges.iter();
    let others =
        others.filter(|edge| !is_in_file(&edge.consumer) && !gone.contains(&edge.consumer));
    for edge in others {
        let provider = candidates.iter().find(|one| one.id == edge.provider);
        let still = provider.is_some_and(|one| offering(&one.exports, &edge.interface).is_some());
        match provider {
            Some(provider) if still => edges.push(ComponentEdge {
                consumer: edge.consumer.clone(),
                consumer_digest: edge.consumer_digest.clone(),
                interface: edge.interface.clone(),
                provider: provider.id.clone(),
                provider_digest: provider.digest.clone(),
            }),
            Some(_) if edge.required => {
                wrong.push(needed(now, edge.consumer.as_str(), &edge.provider))
            }
            None if edge.required && gone.contains(&edge.provider) => {
                wrong.push(needed(now, edge.consumer.as_str(), &edge.provider));
            }
            _ => {}
        }
    }
    if wrong.is_empty() {
        Ok(edges)
    } else {
        Err(wrong)
    }
}

fn needed(now: &Now, consumer: &str, provider: &str) -> String {
    let standing = &now.standing;
    let named = |app: &str| {
        let manifest = standing.app(app).map(|found| &found.manifest_json);
        let name = manifest.and_then(|manifest| shown_name_in(manifest, "en"));
        name.unwrap_or(app).to_owned()
    };
    let who = if now.reach.reaches(consumer) {
        named(consumer)
    } else {
        "Another app".to_owned()
    };
    format!(
        "{who} still needs {}, which would no longer offer it.",
        named(provider)
    )
}

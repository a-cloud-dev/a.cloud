use std::collections::BTreeMap;

use acloud_api::{PlannedAction, PlannedApp, WantedApp};
use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;
use acloud_platform::secrets::hosts_of;
use acloud_platform::servers::approved;
use acloud_platform::{ApprovedServer, NewSecret};
use acloud_plugins::PluginManifest;

use crate::services::component_runtime::{SetChange, WantedSecret};

pub(super) struct Part<'a> {
    pub(super) id: &'a str,
    pub(super) wanted: &'a WantedApp,
    pub(super) manifest: &'a PluginManifest,
}

fn listed<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<&str> = names.map(String::as_str).collect();
    if names.is_empty() {
        "It has none.".to_owned()
    } else {
        format!("It has: {}.", names.join(", "))
    }
}

fn named(server: &ApprovedServer) -> String {
    let network = if server.in_network {
        " in the own network"
    } else {
        ""
    };
    format!("{} {}:{}{network}", server.need, server.host, server.port)
}

fn changed(plan: &mut PlannedApp, sentence: String) {
    if plan.action == PlannedAction::Nothing {
        plan.action = PlannedAction::Change;
    }
    plan.changes.push(sentence);
}

impl Part<'_> {
    fn wanted_servers(&self) -> Result<Vec<ApprovedServer>, Vec<String>> {
        let (app, version) = (&self.manifest.name, &self.manifest.version);
        let mut counted: BTreeMap<&str, usize> = BTreeMap::new();
        let mut wrong = Vec::new();
        for server in &self.wanted.servers {
            *counted.entry(server.need.as_str()).or_default() += 1;
            match self.manifest.servers.get(&server.need) {
                None => wrong.push(format!(
                    "{app} {version} has no place for a server {}. {}",
                    server.need,
                    listed(self.manifest.servers.keys())
                )),
                Some(place) if !place.many && counted[server.need.as_str()] == 2 => {
                    wrong.push(format!("{app} takes only one server for {}.", server.need));
                }
                Some(_) => {}
            }
        }
        if !wrong.is_empty() {
            return Err(wrong);
        }
        let servers = self.wanted.servers.iter().map(|server| ApprovedServer {
            need: server.need.clone(),
            host: server.host.trim().to_ascii_lowercase(),
            port: i32::from(server.port),
            in_network: server.in_network,
            ca: None,
        });
        Ok(servers.collect())
    }

    pub(super) async fn servers(
        &self,
        cloud: &Cloud,
        (plan, change): (&mut PlannedApp, &mut SetChange),
    ) -> acloud_base::Result<Vec<String>> {
        let wanted = match self.wanted_servers() {
            Ok(wanted) => wanted,
            Err(wrong) => return Ok(wrong),
        };
        let at = (DEFAULT_COMPONENT_SCOPE, self.id);
        let before = approved(&mut *cloud.connection().await?, at).await?;
        let same = |one: &ApprovedServer, other: &ApprovedServer| {
            (&one.need, &one.host, one.port) == (&other.need, &other.host, other.port)
        };
        let id = || self.id.to_owned();
        for old in &before {
            let kept = wanted.iter().find(|new| same(old, new));
            let is_narrowed = kept.is_some_and(|new| old.in_network && !new.in_network);
            if kept.is_none() || is_narrowed {
                changed(plan, format!("- server {}", named(old)));
                let gone = (id(), old.host.clone(), old.port);
                change.gone_servers.push(gone);
            }
        }
        for new in wanted {
            match before.iter().find(|old| same(old, &new)) {
                Some(old) if old.in_network == new.in_network => {}
                Some(old) if new.in_network => {
                    changed(plan, format!("+ server {}", named(&new)));
                    change.opened.push((id(), old.host.clone(), old.port));
                }
                found => {
                    changed(plan, format!("+ server {}", named(&new)));
                    let ca = found.and_then(|old| old.ca.clone());
                    change.servers.push((id(), ApprovedServer { ca, ..new }));
                }
            }
        }
        Ok(Vec::new())
    }

    fn without_value(&self, secret: &str) -> String {
        let app = &self.manifest.name;
        format!("The value of the secret {secret} of {app} is missing.")
    }

    fn unknown_secret(&self, secret: &str, names: &[&String]) -> String {
        let (app, version) = (&self.manifest.name, &self.manifest.version);
        let known = listed(names.iter().copied());
        format!("{app} {version} has no secret {secret}. {known}")
    }

    pub(super) async fn secrets(
        &self,
        cloud: &Cloud,
        (plan, change): (&mut PlannedApp, &mut SetChange),
    ) -> acloud_base::Result<Vec<String>> {
        let manifest = self.manifest;
        let names: Vec<&String> = manifest
            .secrets
            .keys()
            .chain(manifest.signing.keys())
            .collect();
        let asked: Vec<&str> = names.iter().map(|name| name.as_str()).collect();
        let at = (DEFAULT_COMPONENT_SCOPE, self.id);
        let before = hosts_of(&mut *cloud.connection().await?, at, &asked).await?;
        let mut wrong = Vec::new();
        for (name, secret) in &self.wanted.secrets {
            let is_same = before.get(name).is_some_and(|host| *host == secret.host);
            let value = match (asked.contains(&name.as_str()), &secret.value) {
                (true, Some(value)) => value,
                (true, None) if is_same => continue,
                (true, None) => {
                    wrong.push(self.without_value(name));
                    continue;
                }
                (false, _) => {
                    wrong.push(self.unknown_secret(name, &names));
                    continue;
                }
            };
            if is_same {
                plan.notes
                    .push(format!("The secret {name} is written again."));
            } else {
                changed(
                    plan,
                    format!("+ secret {name} {}", secret.host).trim().to_owned(),
                );
            }
            change.secrets.push(WantedSecret {
                app: self.id.to_owned(),
                name: name.clone(),
                new: NewSecret {
                    value: value.clone(),
                    host: secret.host.clone(),
                },
            });
        }
        let unnamed = before
            .keys()
            .filter(|name| !self.wanted.secrets.contains_key(*name));
        let unnamed =
            unnamed.map(|name| format!("The secret {name} is not in the file. It stays as it is."));
        plan.notes.extend(unnamed);
        Ok(wrong)
    }
}

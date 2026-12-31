use std::collections::BTreeMap;

use acloud_api::{
    ManagePlanView, PlannedAction, PlannedApp, PlannedChange, PlannedMark, PlannedPart, WantedApp,
    WantedState,
};
use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_apps::Unfinished;
use acloud_core::Cloud;
use acloud_people::By;
use acloud_platform::secrets::{Secrets, hosts_of};
use acloud_platform::servers::{ServerChange, approved};
use acloud_platform::{ApprovedServer, NewSecret};
use acloud_plugins::PluginManifest;

use crate::services::component_runtime::{SetChange, Tried, WantedSecret};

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

fn server_line(mark: PlannedMark, server: &ApprovedServer) -> PlannedChange {
    let network = if server.in_network {
        " in the own network"
    } else {
        ""
    };
    let ApprovedServer {
        need, host, port, ..
    } = server;
    let says = format!("Connect to {host}:{port}{network} (server {need})");
    PlannedChange::new(
        (mark, PlannedPart::Server),
        format!("{need} {host}:{port}"),
        says,
    )
}

fn sent_to(what: String, host: &str) -> String {
    if host.is_empty() {
        what
    } else {
        format!("{what}, sent only to {host}")
    }
}

fn secret_line(mark: PlannedMark, (name, host): (&str, &str)) -> PlannedChange {
    let says = sent_to(format!("secret {name}"), host);
    PlannedChange::new((mark, PlannedPart::Secret), name, says)
}

fn new_value_line((name, host): (&str, &str)) -> PlannedChange {
    let says = sent_to(format!("secret {name}: new value"), host);
    PlannedChange::new((PlannedMark::Change, PlannedPart::Secret), name, says)
}

fn changed(plan: &mut PlannedApp, change: PlannedChange) {
    if plan.action == PlannedAction::Nothing {
        plan.action = PlannedAction::Change;
    }
    plan.changes.push(change);
}

pub(super) fn consequences(
    view: &mut ManagePlanView,
    (wanted, manifests): (&WantedState, &BTreeMap<String, PluginManifest>),
    tried: Tried,
) -> Vec<String> {
    let mut wrong = Vec::new();
    for secret in tried.forgotten {
        let (app, name, host) = (&secret.app, &secret.name, &secret.host);
        let named = wanted.apps.get(app).map(|app| &app.secrets);
        if named.is_some_and(|secrets| secrets.contains_key(name)) {
            let shown = manifests.get(app).map_or(app, |manifest| &manifest.name);
            wrong.push(format!(
                "The secret {name} of {shown} goes to {host}, which is no longer one of its servers. \
                 Take the secret out of the file too, or keep the server."
            ));
        } else if let Some(plan) = view.apps.iter_mut().find(|plan| plan.app == *app) {
            let is_kept_note = |note: &String| *note == stays(name);
            plan.notes.retain(|note| !is_kept_note(note));
            changed(plan, secret_line(PlannedMark::Remove, (name, host)));
        }
    }
    for app in tried.returned {
        if let Some(plan) = view.apps.iter_mut().find(|plan| plan.app == app) {
            plan.notes
                .push("Its data from before is still here and is used again.".to_owned());
        }
    }
    wrong
}

pub(super) fn half_way(last: Unfinished) -> Vec<String> {
    let (taken_back, stays) = match last {
        Unfinished::Running => {
            let said = "An apply of this set is running, or its server has just gone. \
                 How it ended is known within a minute.";
            return vec![said.to_owned()];
        }
        Unfinished::Stopped { taken_back, stays } => (taken_back, stays),
    };
    let said = "The last apply of this set stopped half way: its server went away, or an \
         administrator ended it. It changed no app.";
    let mut told = vec![said.to_owned()];
    if !taken_back.is_empty() {
        let names = taken_back.join(", ");
        told.push(format!(
            "What it changed about these sources was undone: {names}."
        ));
    }
    if !stays.is_empty() {
        let names = stays.join(", ");
        told.push(format!(
            "These sources and the trust in them stay: {names}."
        ));
    }
    told
}

fn stays(secret: &str) -> String {
    format!("The secret {secret} is not in the file. It stays as it is.")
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
        let mut servers = ServerChange::default();
        for old in &before {
            if !wanted.iter().any(|new| same(old, new)) {
                changed(plan, server_line(PlannedMark::Remove, old));
                servers.gone.push((old.host.clone(), old.port));
            }
        }
        for new in wanted {
            match before.iter().find(|old| same(old, &new)) {
                Some(old) if old.in_network == new.in_network => {}
                Some(old) if new.in_network => {
                    changed(plan, server_line(PlannedMark::Change, &new).widening(true));
                    servers.opened.push((old.host.clone(), old.port));
                }
                Some(old) => {
                    let line = server_line(PlannedMark::Change, &new);
                    let says = format!("{}, no longer in the own network", line.says);
                    changed(plan, PlannedChange { says, ..line });
                    servers.narrowed.push((old.host.clone(), old.port));
                }
                None => {
                    changed(plan, server_line(PlannedMark::Add, &new).widening(true));
                    servers.added.push(new);
                }
            }
        }
        if servers != ServerChange::default() {
            change.servers.push((self.id.to_owned(), servers));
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
        (cloud, kept, by): (&Cloud, &Secrets, &By<'_>),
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
            if !asked.contains(&name.as_str()) {
                wrong.push(self.unknown_secret(name, &names));
                continue;
            }
            let host = before.get(name);
            let is_there = host == Some(&secret.host);
            let Some(value) = &secret.value else {
                if !is_there {
                    wrong.push(self.without_value(name));
                }
                continue;
            };
            let new = NewSecret {
                value: value.clone(),
                host: secret.host.clone(),
            };
            if is_there && kept.is_stored((at.0, at.1, name), &new, by).await? {
                continue;
            }
            let line = match host {
                Some(_) if is_there => new_value_line((name, &secret.host)),
                Some(_) => secret_line(PlannedMark::Change, (name, &secret.host)),
                None => secret_line(PlannedMark::Add, (name, &secret.host)),
            };
            changed(plan, line.widening(true));
            change.secrets.push(WantedSecret {
                app: self.id.to_owned(),
                name: name.clone(),
                new,
            });
        }
        let unnamed = before
            .keys()
            .filter(|name| !self.wanted.secrets.contains_key(*name));
        plan.notes.extend(unnamed.map(|name| stays(name)));
        Ok(wrong)
    }
}

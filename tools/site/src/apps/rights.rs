mod groups;

use acloud_rights::{FREE_INTERFACES, OutgoingRight, port_capability};

use crate::config::Config;
use crate::error::Result;
use crate::registry::{Entry, Hosts, Translated};
pub use groups::{Group, Known, blank, known};

const ALWAYS_ENCRYPTED: &str = "always";

struct Asked<'a> {
    capability: String,
    resource: Option<String>,
    why: Option<&'a Translated>,
}

fn asked<'a>(capability: &str, resource: Option<String>, why: Option<&'a Translated>) -> Asked<'a> {
    Asked {
        capability: capability.to_owned(),
        resource,
        why,
    }
}

pub fn of(entry: &Entry, config: &Config) -> Result<Vec<Group>> {
    let scopes = entry
        .scopes
        .iter()
        .filter(|scope| !FREE_INTERFACES.contains(&scope.as_str()))
        .map(|scope| asked(scope, None, None));
    let hosts = entry.http_hosts.iter();
    let ports = entry.ports.iter().map(|port| {
        let capability = port_capability(port.encryption == ALWAYS_ENCRYPTED);
        asked(capability, Some(port.port.to_string()), None)
    });
    let all = scopes
        .chain(hosts.map(|host| asked("http", Some(host.clone()), None)))
        .chain(ports)
        .chain(outgoing(entry))
        .collect();
    groups::grouped(all, config)
}

fn outgoing(entry: &Entry) -> Vec<Asked<'_>> {
    let connects = entry.connects.values().flat_map(|section| {
        let rights: Vec<OutgoingRight> = match &section.hosts {
            Hosts::Any(_) => section
                .ports
                .iter()
                .map(|port| OutgoingRight::anywhere(*port))
                .collect(),
            Hosts::Named(hosts) => hosts
                .iter()
                .flat_map(|host| {
                    let ports = section.ports.iter();
                    ports.map(move |port| OutgoingRight::somewhere(host, *port))
                })
                .collect(),
        };
        rights
            .into_iter()
            .map(|right| asked(right.capability, right.resource, Some(&section.why)))
    });
    let lookups = entry.lookups.iter().map(|section| {
        let right = OutgoingRight::lookups();
        asked(right.capability, right.resource, Some(&section.why))
    });
    connects.chain(lookups).collect()
}

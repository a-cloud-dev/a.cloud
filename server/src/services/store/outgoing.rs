use std::collections::BTreeMap;

use acloud_api::StorePermission;
use acloud_core::plugins::OutgoingRight;
use acloud_plugins::{ConnectSection, Hosts, LookupsSection};

fn asked(right: OutgoingRight) -> StorePermission {
    StorePermission {
        capability: right.capability.to_owned(),
        resource: right.resource,
    }
}

fn rights_of(section: &ConnectSection) -> Vec<OutgoingRight> {
    let ports = section.ports.iter();
    match &section.hosts {
        Hosts::Any(_) => ports.map(|port| OutgoingRight::anywhere(*port)).collect(),
        Hosts::These(hosts) => ports
            .flat_map(|port| {
                hosts
                    .iter()
                    .map(|host| OutgoingRight::somewhere(host, *port))
            })
            .collect(),
    }
}

pub(crate) fn permissions(
    connects: &BTreeMap<String, ConnectSection>,
    lookups: Option<&LookupsSection>,
) -> Vec<StorePermission> {
    let connects = connects.values().flat_map(rights_of);
    connects
        .chain(lookups.map(|_| OutgoingRight::lookups()))
        .map(asked)
        .collect()
}

pub(crate) fn reason<'a>(
    connects: &'a BTreeMap<String, ConnectSection>,
    lookups: Option<&'a LookupsSection>,
    permission: &StorePermission,
) -> Option<&'a BTreeMap<String, String>> {
    let is_asked = |right: OutgoingRight| asked(right) == *permission;
    let connect = connects
        .values()
        .find(|section| rights_of(section).into_iter().any(is_asked));
    connect.map(|section| &section.why).or_else(|| {
        lookups
            .filter(|_| is_asked(OutgoingRight::lookups()))
            .map(|section| &section.why)
    })
}

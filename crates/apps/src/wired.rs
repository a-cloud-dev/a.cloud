use std::collections::{BTreeMap, BTreeSet};

use acloud_rights::Refusals;

use super::resolve::Graph;

pub(super) type Wired<'a> = (&'a str, BTreeSet<(&'a str, &'a str)>);

pub(super) fn wired<'a>(graph: &'a Graph, refused: &Refusals) -> BTreeMap<&'a str, Wired<'a>> {
    graph
        .order
        .iter()
        .map(|member| {
            let used = graph
                .edges
                .iter()
                .filter(|edge| edge.consumer == member.plugin)
                .filter(|edge| !refused.connection(&edge.consumer, &edge.interface, &edge.provider))
                .map(|edge| (edge.interface.as_str(), edge.provider.as_str()));
            let wired = (member.digest.as_str(), used.collect());
            (member.plugin.as_str(), wired)
        })
        .collect()
}

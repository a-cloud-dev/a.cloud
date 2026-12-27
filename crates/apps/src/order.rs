use std::collections::BTreeMap;

use super::resolve::{ArtifactRef, BoundEdge, MAX_COMPONENT_DEPTH, Node, ResolveError};

struct Sorter<'a> {
    providers: BTreeMap<&'a str, Vec<&'a str>>,
    depth: BTreeMap<&'a str, usize>,
    path: Vec<&'a str>,
    order: Vec<&'a str>,
}

impl<'a> Sorter<'a> {
    fn visit(&mut self, plugin: &'a str) -> Result<usize, ResolveError> {
        if let Some(depth) = self.depth.get(plugin) {
            return Ok(*depth);
        }
        if let Some(start) = self.path.iter().position(|seen| *seen == plugin) {
            let mut path: Vec<String> =
                self.path[start..].iter().map(|p| (*p).to_owned()).collect();
            path.push(plugin.to_owned());
            return Err(ResolveError::Cycle { path });
        }
        self.path.push(plugin);
        let mut depth = 0;
        for provider in self.providers.get(plugin).cloned().unwrap_or_default() {
            depth = depth.max(self.visit(provider)? + 1);
            if depth > MAX_COMPONENT_DEPTH {
                return Err(ResolveError::TooDeep {
                    path: self.path.iter().map(|p| (*p).to_owned()).collect(),
                });
            }
        }
        self.path.pop();
        self.depth.insert(plugin, depth);
        self.order.push(plugin);
        Ok(depth)
    }
}

pub(super) fn sort<'a>(
    nodes: &BTreeMap<&'a str, Node<'a>>,
    edges: &'a [BoundEdge],
) -> Result<Vec<ArtifactRef>, ResolveError> {
    let mut providers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for edge in edges {
        providers
            .entry(edge.consumer.as_str())
            .or_default()
            .push(edge.provider.as_str());
    }
    let mut sorter = Sorter {
        providers,
        depth: BTreeMap::new(),
        path: Vec::new(),
        order: Vec::new(),
    };
    for plugin in nodes.keys() {
        sorter.visit(plugin)?;
    }
    Ok(sorter
        .order
        .iter()
        .filter_map(|plugin| nodes.get(plugin))
        .map(|node| node.candidate.artifact.clone())
        .collect())
}

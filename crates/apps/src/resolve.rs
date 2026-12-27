use std::collections::{BTreeMap, BTreeSet};

use super::held::Held;
use super::interface::Interface;
use super::order::sort;
use acloud_rights::{Connection, Refusals};

pub const MAX_COMPONENT_NODES: usize = 128;
pub const MAX_COMPONENT_EDGES: usize = 1024;
pub const MAX_COMPONENT_DEPTH: usize = 16;
pub const MAX_COMPONENT_INTERFACES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRef {
    pub plugin: String,
    pub digest: String,
}

impl ArtifactRef {
    pub fn new(plugin: impl Into<String>, digest: impl Into<String>) -> Self {
        Self {
            plugin: plugin.into(),
            digest: digest.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentImport {
    pub interface: String,
    pub required: bool,
}

impl ComponentImport {
    pub fn new(interface: impl Into<String>, required: bool) -> Self {
        Self {
            interface: interface.into(),
            required,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentCandidate {
    pub artifact: ArtifactRef,
    pub trusted: bool,
    pub enabled: bool,
    pub imports: Vec<ComponentImport>,
    pub exports: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ComponentEdge {
    pub consumer: String,
    pub consumer_digest: String,
    pub interface: String,
    pub provider: String,
    pub provider_digest: String,
}

impl ComponentEdge {
    pub(super) fn connection<'a>(&'a self, scope: &'a str) -> Connection<'a> {
        Connection {
            scope,
            consumer: &self.consumer,
            consumer_digest: &self.consumer_digest,
            interface: &self.interface,
            provider: &self.provider,
            provider_digest: &self.provider_digest,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct BoundEdge {
    pub consumer: String,
    pub consumer_digest: String,
    #[sqlx(rename = "interface_id")]
    pub interface: String,
    pub provider: String,
    pub provider_digest: String,
    #[sqlx(rename = "provider_export")]
    pub export: String,
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    pub order: Vec<ArtifactRef>,
    pub edges: Vec<BoundEdge>,
    pub unbound: BTreeSet<(String, String)>,
    pub optional: BTreeSet<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error("{count} plugins exceed the node limit")]
    TooManyNodes { count: usize },
    #[error("{count} bindings exceed the edge limit")]
    TooManyEdges { count: usize },
    #[error("the binding chain {path:?} exceeds the depth limit")]
    TooDeep { path: Vec<String> },
    #[error("{plugin} is listed more than once")]
    DuplicatePlugin { plugin: String },
    #[error("{plugin} declares the malformed interface {interface}")]
    InvalidInterface { plugin: String, interface: String },
    #[error("{plugin} is disabled")]
    DisabledPlugin { plugin: String },
    #[error("the artifact of {plugin} is not signed by a trusted authority")]
    UntrustedArtifact { plugin: String, digest: String },
    #[error("{consumer} requires {interface} and nothing provides it")]
    MissingProvider { consumer: String, interface: String },
    #[error("{consumer} has no approval to use {interface} from {provider}")]
    UnapprovedEdge {
        consumer: String,
        interface: String,
        provider: String,
    },
    #[error("{provider} does not provide a version of {interface} that {consumer} accepts")]
    IncompatibleVersion {
        consumer: String,
        interface: String,
        provider: String,
    },
    #[error("{consumer} has several approved providers for {interface}: {providers:?}")]
    AmbiguousProvider {
        consumer: String,
        interface: String,
        providers: Vec<String>,
    },
    #[error("the bindings form a cycle: {path:?}")]
    Cycle { path: Vec<String> },
}

pub(super) struct Node<'a> {
    pub(super) candidate: &'a ComponentCandidate,
    exports: Vec<(&'a str, Interface)>,
}

pub fn resolve_components(
    candidates: &[ComponentCandidate],
    approved: &[ComponentEdge],
) -> Result<Graph, ResolveError> {
    let none = Refusals::default();
    resolve_keeping(candidates, approved, &Held::default(), &none)
}

pub(super) fn resolve_keeping(
    candidates: &[ComponentCandidate],
    approved: &[ComponentEdge],
    held: &Held,
    refused: &Refusals,
) -> Result<Graph, ResolveError> {
    let nodes = index(candidates, held)?;
    let mut edges = Vec::new();
    let mut unbound = BTreeSet::new();
    let mut optional = BTreeSet::new();
    for node in nodes.values() {
        let mut imports: Vec<&ComponentImport> = node.candidate.imports.iter().collect();
        imports.sort_by(|a, b| a.interface.cmp(&b.interface));
        for import in imports {
            if !import.required {
                let own = node.candidate.artifact.plugin.clone();
                optional.insert((own, import.interface.clone()));
            }
            match bind(&nodes, approved, (held, refused), node, import)? {
                Some(edge) => edges.push(edge),
                None => {
                    let own = node.candidate.artifact.plugin.clone();
                    unbound.insert((own, import.interface.clone()));
                }
            }
        }
    }
    if edges.len() > MAX_COMPONENT_EDGES {
        return Err(ResolveError::TooManyEdges { count: edges.len() });
    }
    let order = sort(&nodes, &edges)?;
    let position: BTreeMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(at, artifact)| (artifact.plugin.as_str(), at))
        .collect();
    edges.sort_by(|a, b| {
        (position.get(a.consumer.as_str()), &a.interface)
            .cmp(&(position.get(b.consumer.as_str()), &b.interface))
    });
    Ok(Graph {
        order,
        edges,
        unbound,
        optional,
    })
}

fn index<'a>(
    candidates: &'a [ComponentCandidate],
    held: &Held,
) -> Result<BTreeMap<&'a str, Node<'a>>, ResolveError> {
    if candidates.len() > MAX_COMPONENT_NODES {
        return Err(ResolveError::TooManyNodes {
            count: candidates.len(),
        });
    }
    let mut sorted: Vec<&ComponentCandidate> = candidates.iter().collect();
    sorted.sort_by(|a, b| a.artifact.plugin.cmp(&b.artifact.plugin));
    let mut nodes = BTreeMap::new();
    for candidate in sorted {
        let node = admit(candidate, held)?;
        let plugin = candidate.artifact.plugin.as_str();
        if nodes.insert(plugin, node).is_some() {
            return Err(ResolveError::DuplicatePlugin {
                plugin: plugin.to_owned(),
            });
        }
    }
    Ok(nodes)
}

fn admit<'a>(candidate: &'a ComponentCandidate, held: &Held) -> Result<Node<'a>, ResolveError> {
    let plugin = candidate.artifact.plugin.clone();
    if !candidate.enabled && !held.has_member(&plugin) {
        return Err(ResolveError::DisabledPlugin { plugin });
    }
    if !candidate.trusted {
        return Err(ResolveError::UntrustedArtifact {
            plugin,
            digest: candidate.artifact.digest.clone(),
        });
    }
    let parse = |id: &str| {
        Interface::parse(id).ok_or_else(|| ResolveError::InvalidInterface {
            plugin: plugin.clone(),
            interface: id.to_owned(),
        })
    };
    for import in &candidate.imports {
        parse(&import.interface)?;
    }
    let exports = candidate
        .exports
        .iter()
        .map(|id| Ok((id.as_str(), parse(id)?)))
        .collect::<Result<_, ResolveError>>()?;
    Ok(Node { candidate, exports })
}

fn bind(
    nodes: &BTreeMap<&str, Node<'_>>,
    approved: &[ComponentEdge],
    (held, refused): (&Held, &Refusals),
    consumer: &Node<'_>,
    import: &ComponentImport,
) -> Result<Option<BoundEdge>, ResolveError> {
    let own = &consumer.candidate.artifact;
    let Some(wanted) = Interface::parse(&import.interface) else {
        return Err(ResolveError::InvalidInterface {
            plugin: own.plugin.clone(),
            interface: import.interface.clone(),
        });
    };
    let is_refused = |provider: &str| refused.connection(&own.plugin, &import.interface, provider);
    let mut named = approved_providers(nodes, approved, own, &import.interface);
    named.retain(|provider| !is_refused(provider));
    let (chosen, off): (Vec<&str>, Vec<&str>) = named.into_iter().partition(|provider| {
        nodes.get(provider).is_some_and(|p| p.candidate.enabled)
            || held.has_connection(&own.plugin, &import.interface, provider)
    });
    let usable: Vec<(&ArtifactRef, &str)> = chosen
        .iter()
        .filter_map(|provider| nodes.get(provider))
        .filter_map(|node| Some((&node.candidate.artifact, best_export(node, &wanted)?)))
        .collect();
    let failure = |provider: &str| ResolveError::IncompatibleVersion {
        consumer: own.plugin.clone(),
        interface: import.interface.clone(),
        provider: provider.to_owned(),
    };
    match usable.as_slice() {
        [(provider, export)] => Ok(Some(BoundEdge {
            consumer: own.plugin.clone(),
            consumer_digest: own.digest.clone(),
            interface: import.interface.clone(),
            provider: provider.plugin.clone(),
            provider_digest: provider.digest.clone(),
            export: (*export).to_owned(),
            required: import.required,
        })),
        [] if !import.required => Ok(None),
        [] => match chosen.first() {
            Some(provider) => Err(failure(provider)),
            None if !nodes.keys().any(|found| is_refused(found)) => Err(match off.first() {
                Some(provider) => ResolveError::DisabledPlugin {
                    plugin: (*provider).to_owned(),
                },
                None => unbound(nodes, own, &wanted, &import.interface),
            }),
            None => Ok(None),
        },
        several => Err(ResolveError::AmbiguousProvider {
            consumer: own.plugin.clone(),
            interface: import.interface.clone(),
            providers: several.iter().map(|(p, _)| p.plugin.clone()).collect(),
        }),
    }
}

fn approved_providers<'a>(
    nodes: &BTreeMap<&str, Node<'_>>,
    approved: &'a [ComponentEdge],
    own: &ArtifactRef,
    interface: &str,
) -> BTreeSet<&'a str> {
    approved
        .iter()
        .filter(|edge| {
            edge.consumer == own.plugin
                && edge.consumer_digest == own.digest
                && edge.interface == interface
                && edge.provider != own.plugin
                && nodes
                    .get(edge.provider.as_str())
                    .is_some_and(|p| p.candidate.artifact.digest == edge.provider_digest)
        })
        .map(|edge| edge.provider.as_str())
        .collect()
}

fn best_export<'a>(node: &Node<'a>, wanted: &Interface) -> Option<&'a str> {
    node.exports
        .iter()
        .filter(|(_, export)| wanted.is_satisfied_by(export))
        .max_by(|(_, a), (_, b)| a.version.cmp(&b.version))
        .map(|(id, _)| *id)
}

fn unbound(
    nodes: &BTreeMap<&str, Node<'_>>,
    consumer: &ArtifactRef,
    wanted: &Interface,
    interface: &str,
) -> ResolveError {
    let others = || {
        nodes
            .iter()
            .filter(|(plugin, _)| **plugin != consumer.plugin)
    };
    let consumer = consumer.plugin.clone();
    let interface = interface.to_owned();
    if let Some((provider, _)) = others().find(|(_, node)| best_export(node, wanted).is_some()) {
        return ResolveError::UnapprovedEdge {
            consumer,
            interface,
            provider: (*provider).to_owned(),
        };
    }
    let same_name =
        others().find(|(_, node)| node.exports.iter().any(|(_, e)| e.name == wanted.name));
    match same_name {
        Some((provider, _)) => ResolveError::IncompatibleVersion {
            consumer,
            interface,
            provider: (*provider).to_owned(),
        },
        None => ResolveError::MissingProvider {
            consumer,
            interface,
        },
    }
}

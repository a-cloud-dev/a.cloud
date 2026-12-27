use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use bytes::Bytes;

use crate::{
    auth::{HopRequest, Provider},
    error::{Error, Result},
    pool::Loaded,
    ready::Wanted,
    shape::{ComponentShape, InterfaceKind, incompatible},
    types::{Digest, GenerationId, PluginId},
};

#[derive(Clone, Debug)]
pub struct Artifact {
    pub plugin: PluginId,
    pub digest: Digest,
    pub bytes: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub consumer: PluginId,
    pub interface: String,
    pub provider: PluginId,
    pub export: String,
}

#[derive(Clone, Debug)]
pub struct GenerationSpec {
    pub id: GenerationId,
    pub artifacts: Vec<Artifact>,
    pub edges: Vec<Edge>,
    pub unbound: Vec<(PluginId, String)>,
    pub optional: Vec<(PluginId, String)>,
    pub kept: Vec<PluginId>,
}

#[derive(Clone, Debug)]
pub struct PreparedPlugin {
    pub plugin: PluginId,
    pub digest: Digest,
    pub shape: Arc<ComponentShape>,
    pub works_without: Vec<PluginId>,
    pub left_out: Option<LeftOut>,
}

#[derive(Clone, Debug)]
pub enum LeftOut {
    Preparing(Wanted),
    Outdated,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Absence {
    Preparing,
    NeedsUpdate,
    Refused,
}

impl From<&LeftOut> for Absence {
    fn from(why: &LeftOut) -> Self {
        match why {
            LeftOut::Preparing(_) => Self::Preparing,
            LeftOut::Outdated => Self::NeedsUpdate,
            LeftOut::Refused => Self::Refused,
        }
    }
}

impl PreparedPlugin {
    pub(crate) fn left_out(plugin: PluginId, digest: Digest, why: LeftOut) -> Self {
        Self {
            plugin,
            digest,
            shape: Arc::default(),
            works_without: Vec::new(),
            left_out: Some(why),
        }
    }

    pub const fn is_left_out(&self) -> bool {
        self.left_out.is_some()
    }

    pub const fn is_preparing(&self) -> bool {
        matches!(self.left_out, Some(LeftOut::Preparing(_)))
    }
}

pub(crate) struct Member {
    pub(crate) digest: Digest,
    pub(crate) loaded: Arc<Loaded>,
}

pub(crate) struct GenerationData {
    pub(crate) id: GenerationId,
    pub(crate) members: HashMap<PluginId, Member>,
    edges: HashMap<PluginId, HashMap<String, Edge>>,
    optional: HashSet<(PluginId, String)>,
    left_out: HashSet<PluginId>,
}

impl GenerationData {
    pub(crate) fn link(
        id: GenerationId,
        (members, left_out): (HashMap<PluginId, Member>, HashSet<PluginId>),
        edges: Vec<Edge>,
        unbound: &[(PluginId, String)],
        optional: &[(PluginId, String)],
    ) -> Result<Self> {
        let mut optional: HashSet<(PluginId, String)> = optional.iter().cloned().collect();
        let mut linked: HashMap<PluginId, HashMap<String, Edge>> = HashMap::new();
        for edge in edges {
            if left_out.contains(&edge.consumer) {
                continue;
            }
            if left_out.contains(&edge.provider) {
                optional.insert((edge.consumer, edge.interface));
                continue;
            }
            let may_be_left = optional.contains(&(edge.consumer.clone(), edge.interface.clone()));
            match check_edge(&members, &edge) {
                Ok(()) => {}
                Err(_) if may_be_left => continue,
                Err(error) => return Err(error),
            }
            let interface = edge.interface.clone();
            let consumer = linked.entry(edge.consumer.clone()).or_default();
            if consumer.insert(interface, edge.clone()).is_some() {
                return Err(incompatible(format!(
                    "{} has two providers for {}",
                    edge.consumer, edge.interface
                )));
            }
        }
        check_complete(&members, &linked, (unbound, &optional))?;
        check_acyclic(&linked)?;
        Ok(Self {
            id,
            members,
            edges: linked,
            optional,
            left_out,
        })
    }

    pub(crate) fn is_optional(&self, request: &HopRequest) -> bool {
        self.optional
            .contains(&(request.consumer.clone(), request.interface.clone()))
    }

    pub(crate) fn is_absent(&self, request: &HopRequest) -> bool {
        self.is_optional(request) && !self.is_bound(&request.consumer, &request.interface)
    }

    fn is_bound(&self, consumer: &PluginId, interface: &str) -> bool {
        self.edges
            .get(consumer)
            .is_some_and(|bound| bound.contains_key(interface))
    }

    pub(crate) fn works_without(&self, consumer: &PluginId) -> Vec<PluginId> {
        let mut peers: Vec<PluginId> = self
            .optional
            .iter()
            .filter(|(plugin, interface)| plugin == consumer && !self.is_bound(plugin, interface))
            .filter(|(plugin, interface)| self.fits_nowhere(plugin, interface))
            .filter_map(|(_, interface)| peer_of(interface))
            .filter(|peer| self.members.contains_key(peer) || self.left_out.contains(peer))
            .collect();
        peers.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        peers.dedup();
        peers
    }

    fn fits_nowhere(&self, consumer: &PluginId, interface: &str) -> bool {
        let shape = |plugin: &PluginId| self.members.get(plugin).map(|m| &m.loaded.shape);
        let wanted = shape(consumer).and_then(|found| found.import(interface));
        let offered = peer_of(interface)
            .and_then(|peer| shape(&peer))
            .into_iter()
            .flat_map(|found| &found.exports)
            .find(|export| unversioned(&export.name) == unversioned(interface));
        wanted.zip(offered).is_none_or(|(wanted, offered)| {
            major(&offered.name) != major(&wanted.name)
                || wanted
                    .functions
                    .iter()
                    .any(|(name, function)| offered.functions.get(name) != Some(function))
        })
    }

    pub(crate) fn target(&self, request: &HopRequest, provider: &Provider) -> Result<&Loaded> {
        let edge = self
            .edges
            .get(&request.consumer)
            .and_then(|bound| bound.get(&request.interface))
            .ok_or_else(|| Error::Unavailable("no binding in this generation".into()))?;
        if edge.provider != provider.plugin || edge.export != provider.export {
            return Err(incompatible(
                "authorized provider differs from the generation binding",
            ));
        }
        self.members
            .get(&provider.plugin)
            .filter(|member| member.digest == provider.digest)
            .map(|member| member.loaded.as_ref())
            .ok_or_else(|| incompatible("authorized digest differs from the generation"))
    }
}

fn check_edge(members: &HashMap<PluginId, Member>, edge: &Edge) -> Result<()> {
    let shape = |plugin: &PluginId| {
        members
            .get(plugin)
            .map(|member| &member.loaded.shape)
            .ok_or_else(|| incompatible(format!("{plugin} is not part of the generation")))
    };
    let import = shape(&edge.consumer)?
        .import(&edge.interface)
        .filter(|found| found.kind == InterfaceKind::Business)
        .ok_or_else(|| {
            incompatible(format!(
                "{} does not import {}",
                edge.consumer, edge.interface
            ))
        })?;
    let export = shape(&edge.provider)?.export(&edge.export).ok_or_else(|| {
        incompatible(format!("{} does not export {}", edge.provider, edge.export))
    })?;
    for (name, wanted) in &import.functions {
        if export.functions.get(name) != Some(wanted) {
            return Err(incompatible(format!(
                "{}#{name} does not match {}#{name}",
                edge.interface, edge.export
            )));
        }
    }
    Ok(())
}

type Import = (PluginId, String);

fn check_complete(
    members: &HashMap<PluginId, Member>,
    edges: &HashMap<PluginId, HashMap<String, Edge>>,
    (unbound, optional): (&[Import], &HashSet<Import>),
) -> Result<()> {
    for (plugin, member) in members {
        let missing = member.loaded.shape.imports.iter().find(|import| {
            import.kind == InterfaceKind::Business
                && !import.functions.is_empty()
                && edges
                    .get(plugin)
                    .is_none_or(|bound| !bound.contains_key(&import.name))
                && !optional.contains(&(plugin.clone(), import.name.clone()))
                && !unbound
                    .iter()
                    .any(|(left, name)| left == plugin && *name == import.name)
        });
        if let Some(import) = missing {
            return Err(incompatible(format!(
                "{plugin} has no provider for {}",
                import.name
            )));
        }
    }
    Ok(())
}

fn unversioned(interface: &str) -> &str {
    interface
        .split_once('@')
        .map_or(interface, |(name, _)| name)
}

fn major(interface: &str) -> Option<&str> {
    let (_, version) = interface.split_once('@')?;
    version.split('.').next()
}

fn peer_of(interface: &str) -> Option<PluginId> {
    let (peer, _) = interface.strip_prefix("plugin:")?.split_once('/')?;
    Some(PluginId::new(peer))
}

fn check_acyclic(edges: &HashMap<PluginId, HashMap<String, Edge>>) -> Result<()> {
    let mut done = HashSet::new();
    edges
        .keys()
        .try_for_each(|plugin| visit(plugin, edges, &mut Vec::new(), &mut done))
}

fn visit<'a>(
    plugin: &'a PluginId,
    edges: &'a HashMap<PluginId, HashMap<String, Edge>>,
    path: &mut Vec<&'a PluginId>,
    done: &mut HashSet<&'a PluginId>,
) -> Result<()> {
    if done.contains(plugin) {
        return Ok(());
    }
    if path.contains(&plugin) {
        return Err(incompatible(format!("bindings form a cycle at {plugin}")));
    }
    path.push(plugin);
    for edge in edges.get(plugin).into_iter().flat_map(HashMap::values) {
        visit(&edge.provider, edges, path, done)?;
    }
    path.pop();
    done.insert(plugin);
    Ok(())
}

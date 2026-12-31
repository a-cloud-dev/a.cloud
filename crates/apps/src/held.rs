use std::collections::BTreeSet;

use sqlx::PgConnection;

use super::generations::load_graph;
use super::resolve::{ComponentCandidate, ComponentEdge, Graph};

#[derive(Default)]
pub(super) struct Held {
    members: BTreeSet<String>,
    connections: BTreeSet<(String, String, String)>,
}

impl Held {
    pub(super) fn of(graph: Option<&Graph>) -> Self {
        let Some(graph) = graph else {
            return Self::default();
        };
        let members = graph.order.iter().map(|member| member.plugin.clone());
        let connections = graph.edges.iter().map(|edge| {
            (
                edge.consumer.clone(),
                edge.interface.clone(),
                edge.provider.clone(),
            )
        });
        Self {
            members: members.collect(),
            connections: connections.collect(),
        }
    }

    pub(super) async fn load(
        tx: &mut PgConnection,
        scope: &str,
        active: i64,
    ) -> acloud_base::Result<Self> {
        let graph = load_graph(tx, scope, active).await?;
        Ok(Self::of(graph.as_ref().map(|(_, graph)| graph)))
    }

    pub(super) fn has_member(&self, plugin: &str) -> bool {
        self.members.contains(plugin)
    }

    pub(super) fn has_connection(&self, consumer: &str, interface: &str, provider: &str) -> bool {
        let wanted = (
            consumer.to_owned(),
            interface.to_owned(),
            provider.to_owned(),
        );
        self.connections.contains(&wanted)
    }

    pub(super) fn refused<'a>(
        &self,
        connections: &'a [ComponentEdge],
        components: &[ComponentCandidate],
    ) -> Option<&'a ComponentEdge> {
        connections.iter().find(|edge| {
            let is_off = components
                .iter()
                .any(|found| found.artifact.plugin == edge.provider && !found.enabled);
            is_off && !self.has_connection(&edge.consumer, &edge.interface, &edge.provider)
        })
    }
}

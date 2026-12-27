use acloud_apps::{ArtifactRef, ComponentError, DEFAULT_COMPONENT_SCOPE, Graph, Which};
use acloud_runtime::{Artifact, Digest, PluginId};
use bytes::Bytes;

use super::failure::Failure;
use super::running::Core;

impl Core {
    pub(super) async fn next_number(&self) -> Result<i64, Failure> {
        let mut c = self.cloud.connection().await?;
        let standing = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
        Ok(standing.active.unwrap_or(0) + 1)
    }

    pub(super) async fn require_unchanged(
        &self,
        number: i64,
        is_same: bool,
        expected: i64,
    ) -> Result<(), Failure> {
        let mut c = self.cloud.connection().await?;
        let standing = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
        if is_same && standing.active.unwrap_or(0) + 1 == number {
            return Ok(());
        }
        Err(Failure::Component(ComponentError::Conflict {
            expected,
            actual: standing.revision,
        }))
    }

    pub(super) async fn serving_already(&self, graph: &Graph) -> Result<Vec<PluginId>, Failure> {
        let number = acloud_apps::standing(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
        )
        .await?
        .active;
        let Some(number) = number else {
            return Ok(Vec::new());
        };
        let active = acloud_apps::generation(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
            Which::Number(number),
        )
        .await?;
        let held = active.map(|found| found.graph.order).unwrap_or_default();
        Ok(graph
            .order
            .iter()
            .filter(|artifact| held.contains(artifact))
            .map(|artifact| PluginId::new(artifact.plugin.as_str()))
            .collect())
    }

    pub(super) async fn artifacts(
        &self,
        order: &[ArtifactRef],
        unstored: Option<(&ArtifactRef, &Bytes)>,
    ) -> Result<Vec<Artifact>, Failure> {
        let stored: Vec<_> = order
            .iter()
            .filter(|member| unstored.is_none_or(|(new, _)| new != *member))
            .cloned()
            .collect();
        let blobs = acloud_apps::blobs(&mut *self.cloud.connection().await?, &stored).await?;
        let mut artifacts = Vec::with_capacity(order.len());
        if let Some((new, bytes)) = unstored {
            artifacts.push(Artifact {
                plugin: PluginId::new(new.plugin.as_str()),
                digest: Digest::new(new.digest.as_str()),
                bytes: bytes.clone(),
            });
        }
        for blob in blobs {
            artifacts.push(Artifact {
                plugin: PluginId::new(blob.artifact.plugin),
                digest: Digest::new(blob.artifact.digest),
                bytes: self.read_blob(&blob.blob_hash).await?,
            });
        }
        if artifacts.len() == order.len() {
            Ok(artifacts)
        } else {
            Err(Failure::Corrupt)
        }
    }

    pub(super) async fn read_blob(&self, hash: &str) -> Result<Bytes, Failure> {
        let limit = acloud_runtime::Limits::default().max_component_bytes as u64;
        let payload = self.cloud.blobs.start(hash, limit + 1).await?;
        if blake3::hash(&payload).to_hex().as_str() != hash {
            return Err(Failure::Corrupt);
        }
        Ok(payload.into())
    }
}

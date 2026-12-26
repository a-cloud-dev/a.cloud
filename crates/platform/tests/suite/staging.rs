use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::plugins::{ArtifactRef, ComponentArtifact, ComponentError, ComponentStaging};
use acloud_files::blobs::BlobStream;
use bytes::Bytes;

use crate::guest::guest;
use crate::manifest::EXPORTS;

pub async fn stage(
    cloud: &Cloud,
    plugin: &str,
    version: &str,
    manifest: &serde_json::Value,
) -> Result<ArtifactRef, ComponentError> {
    let marked = match version {
        "1.0.0" => guest().to_vec(),
        _ => [guest(), version.as_bytes()].concat(),
    };
    let digest = blake3::hash(&marked).to_hex().to_string();
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from_static(guest()),
    )]));
    let blob = cloud.blobs.store(stream, None, ()).await.unwrap().0.hash;
    let authority = format!("authority-{plugin}");
    let plugins = &cloud.plugins;
    plugins
        .installer
        .trust_authority(&authority, true, &By::System("test"))
        .await
        .unwrap();
    plugins
        .installer
        .stage(
            &ComponentStaging {
                artifact: ComponentArtifact {
                    plugin_id: plugin,
                    version,
                    digest: &digest,
                    blob_hash: &blob,
                    authority: &authority,
                },
                manifest,
                imports: &[],
                exports: &EXPORTS.map(str::to_owned),
                migrations: &[],
                registry_id: None,
            },
            &By::System("test"),
        )
        .await?;
    Ok(ArtifactRef::new(plugin, digest))
}

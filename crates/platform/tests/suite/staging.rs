use acloud_apps::{ArtifactRef, ComponentArtifact, ComponentError, ComponentStaging};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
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
    committed(cloud, async |tx| {
        acloud_apps::trust(
            tx,
            acloud_apps::Trust::Authority(&authority),
            true,
            &By::System("test"),
        )
        .await
    })
    .await
    .unwrap();
    committed(cloud, async |tx| {
        acloud_core::testing::releases::staged(
            tx,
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
        .await
    })
    .await?;
    Ok(ArtifactRef::new(plugin, digest))
}

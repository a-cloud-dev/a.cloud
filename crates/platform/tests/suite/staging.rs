use acloud_apps::{
    ArtifactRef, ComponentArtifact, ComponentError, ComponentStaging, ComponentSubscription,
    PackageFile,
};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_files::blobs::BlobStream;
use bytes::Bytes;

use crate::guest::guest;
use crate::manifest::{EXPORTS, SUBSCRIBED};

pub async fn brought(cloud: &Cloud, plugin: &str, version: &str) -> Vec<PackageFile> {
    let files = [
        ("model.bin", "model of every version".to_owned()),
        ("words/en.txt", format!("words of {plugin} {version}")),
    ];
    let mut stored = Vec::new();
    for (path, text) in files {
        let size = i64::try_from(text.len()).unwrap();
        let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
            Bytes::from(text),
        )]));
        stored.push(PackageFile {
            path: path.to_owned(),
            size,
            blob_hash: cloud.blobs.store(stream, None, ()).await.unwrap().0.hash,
        });
    }
    stored
}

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
    let files = brought(cloud, plugin, version).await;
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
        acloud_apps::stage(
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
                files: &files,
                registry_id: None,
                author: None,
            },
            &By::System("test"),
        )
        .await
        .map(drop)
    })
    .await?;
    Ok(ArtifactRef::new(plugin, digest))
}

fn subscription(artifact: &ArtifactRef, source: &str, name: &str) -> ComponentSubscription {
    ComponentSubscription {
        consumer: artifact.plugin.clone(),
        consumer_digest: artifact.digest.clone(),
        source: source.to_owned(),
        name: name.to_owned(),
        approved: true,
        text: None,
        sender: None,
        undeclared: false,
    }
}

pub async fn approve_events(cloud: &Cloud, scope: &str, artifact: &ArtifactRef) {
    let asked = SUBSCRIBED
        .iter()
        .filter(|(_, name)| !name.starts_with("thing."));
    for (source, name) in asked {
        let approved = subscription(artifact, source, name);
        committed(cloud, async |tx| {
            acloud_apps::hear(tx, scope, &approved, &By::System("test")).await
        })
        .await
        .unwrap();
    }
}

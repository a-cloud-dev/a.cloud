use std::time::Duration;

use acloud_apps::{PluginArtwork, PluginRegistry};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_plugins::artwork::{self, Artwork, Role};
use acloud_plugins::{
    FetchIndexResult, PluginError, RegistryClient, RegistryIndex, RegistryPackageEntry,
};
use bytes::Bytes;
use futures_util::stream;
use tokio::time::{Instant, timeout_at};

const TIME_LIMIT: Duration = Duration::from_secs(45);
const BYTE_BUDGET: u64 = 64 * 1024 * 1024;
const MAX_REPORT: usize = 2000;

#[derive(Debug, thiserror::Error)]
pub(crate) enum SyncError {
    #[error(transparent)]
    Index(#[from] PluginError),
    #[error("the registry did not answer in time")]
    TooSlow,
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
    #[error("the registry index cannot be stored: {0}")]
    Json(#[from] serde_json::Error),
}

struct Budget {
    deadline: Instant,
    left: u64,
}

pub(crate) fn owner(registry: &str) -> String {
    format!("registry:{registry}")
}

pub(crate) async fn sync(
    cloud: &Cloud,
    client: &RegistryClient,
    registry: &PluginRegistry,
    by: &By<'_>,
) -> Result<(), SyncError> {
    let outcome = refresh(cloud, client, registry, by).await;
    let report = match &outcome {
        Ok(Some(problems)) => problems.join("; "),
        Ok(None) => String::new(),
        Err(error) => error.to_string(),
    };
    let report: String = report.chars().take(MAX_REPORT).collect();
    if !matches!(outcome, Ok(None)) || !registry.sync_error.is_empty() {
        let mut tx = cloud.base.begin();
        acloud_apps::registries::record_sync(&mut tx, &registry.id, &report, by).await?;
        tx.commit().await?;
    }
    outcome.map(drop)
}

async fn refresh(
    cloud: &Cloud,
    client: &RegistryClient,
    registry: &PluginRegistry,
    by: &By<'_>,
) -> Result<Option<Vec<String>>, SyncError> {
    let mut budget = Budget {
        deadline: Instant::now() + TIME_LIMIT,
        left: BYTE_BUDGET,
    };
    let fetched = timeout_at(
        budget.deadline,
        client.fetch_index_if_changed(
            &registry.url,
            &registry.public_key_ed25519,
            Some(&registry.etag),
        ),
    )
    .await
    .map_err(|_| SyncError::TooSlow)??;
    let FetchIndexResult::Updated { etag, index } = fetched else {
        return Ok(None);
    };
    let (files, problems) = fetch_artwork(cloud, client, registry, &index, &mut budget).await?;
    let etag = if problems.is_empty() { &etag } else { "" };
    let index = serde_json::to_value(&index)?;
    let mut tx = cloud.base.begin();
    acloud_apps::artwork::replace(&mut tx, &owner(&registry.id), &files, by).await?;
    acloud_apps::registries::keep_index(&mut tx, &registry.id, etag, &index, by).await?;
    tx.commit().await?;
    Ok((!problems.is_empty()).then_some(problems))
}

async fn fetch_artwork(
    cloud: &Cloud,
    client: &RegistryClient,
    registry: &PluginRegistry,
    index: &RegistryIndex,
    budget: &mut Budget,
) -> Result<(Vec<PluginArtwork>, Vec<String>), SyncError> {
    let known =
        acloud_apps::artwork::list(&mut *cloud.connection().await?, &owner(&registry.id)).await?;
    let mut files = Vec::new();
    let mut problems = Vec::new();
    for entry in &index.packages {
        if entry.artwork.is_empty() && entry.runtime != "component" {
            continue;
        }
        let wanted = match artwork::expected(&entry.listing, &entry.artwork) {
            Ok(wanted) => wanted,
            Err(error) => {
                problems.push(format!("{}: {error}", entry.id));
                continue;
            }
        };
        for (role, file) in wanted {
            let stored = known.iter().find(|row| {
                row.app == entry.id && row.path == file.path && row.sha256 == file.sha256
            });
            if let Some(stored) = stored {
                files.push(stored.clone());
                continue;
            }
            match fetch_one(cloud, client, &registry.url, entry, (role, file), budget).await {
                Ok(fetched) => files.push(fetched),
                Err(reason) => problems.push(format!("{}: {reason}", entry.id)),
            }
        }
    }
    Ok((files, problems))
}

async fn fetch_one(
    cloud: &Cloud,
    client: &RegistryClient,
    index_url: &str,
    entry: &RegistryPackageEntry,
    (role, file): (Role, &Artwork),
    budget: &mut Budget,
) -> Result<PluginArtwork, String> {
    budget.left = budget
        .left
        .checked_sub(file.size)
        .ok_or_else(|| format!("{}: the size budget of one sync is used up", file.path))?;
    let bytes = timeout_at(
        budget.deadline,
        client.fetch_artwork(index_url, entry, role, file),
    )
    .await
    .map_err(|_| format!("{}: not loaded within the time limit", file.path))?
    .map_err(|error| error.to_string())?;
    store(cloud, &entry.id, file, bytes.into())
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn store(
    cloud: &Cloud,
    app: &str,
    file: &Artwork,
    bytes: Bytes,
) -> Result<PluginArtwork, acloud_base::Error> {
    let chunk = Ok::<Bytes, std::io::Error>(bytes);
    let (stored, ()) = cloud.blobs.store(stream::iter([chunk]), None, ()).await?;
    Ok(row(app, file, stored.hash))
}

pub(crate) fn row(app: &str, file: &Artwork, blob_hash: String) -> PluginArtwork {
    PluginArtwork {
        app: app.to_owned(),
        path: file.path.clone(),
        sha256: file.sha256.clone(),
        blob_hash,
        media_type: file.media_type.clone(),
        size: i64::try_from(file.size).unwrap_or(i64::MAX),
    }
}

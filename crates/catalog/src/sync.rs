use std::time::Duration;

use acloud_apps::registries::ReadIndex;
use acloud_apps::withdrawals::Withdrawal;
use acloud_apps::{ComponentError, IndexFault, KeyChange, PluginArtwork, PluginRegistry};
use acloud_files::blobs::Blobs;
use acloud_people::By;
use acloud_plugins::artwork::{self, Artwork, Role};
use acloud_plugins::{
    FetchIndexResult, PluginError, RegistryClient, RegistryIndex, RegistryPackageEntry, TokenFault,
    WithdrawnEntry,
};
use bytes::Bytes;
use futures_util::stream;
use tokio::time::{Instant, timeout_at};

use super::At;
use super::token::client_for;

const TIME_LIMIT: Duration = Duration::from_secs(45);
const BYTE_BUDGET: u64 = 64 * 1024 * 1024;
const MAX_REPORT: usize = 2000;

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("the key of the source is not valid")]
    Key,
    #[error(transparent)]
    Index(#[from] PluginError),
    #[error(transparent)]
    Date(IndexFault),
    #[error("the token cannot be sealed")]
    Unsealed,
    #[error("the registry did not answer in time")]
    TooSlow,
    #[error(transparent)]
    Managed(ComponentError),
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
    #[error("the registry index cannot be stored: {0}")]
    Json(#[from] serde_json::Error),
}

impl From<ComponentError> for SourceError {
    fn from(error: ComponentError) -> Self {
        match error {
            ComponentError::Index(fault) => Self::Date(fault),
            ComponentError::Core(error) => Self::Core(error),
            other => Self::Managed(other),
        }
    }
}

impl SourceError {
    pub const fn token_fault(&self) -> Option<TokenFault> {
        match self {
            Self::Index(PluginError::Token(fault)) => Some(*fault),
            _ => None,
        }
    }

    pub(crate) fn report(&self) -> String {
        match self {
            Self::Index(PluginError::Token(fault)) => fault.code().to_owned(),
            Self::Date(fault) => fault.code().to_owned(),
            other => other.to_string(),
        }
    }
}

struct Reading {
    client: RegistryClient,
    deadline: Instant,
    left: u64,
}

pub(crate) fn owner(registry: &str) -> String {
    format!("registry:{registry}")
}

pub(crate) async fn sync(
    at: &At<'_>,
    registry: &PluginRegistry,
    by: &By<'_>,
) -> Result<(), SourceError> {
    let mut tx = at.db.begin();
    acloud_apps::index_age::tell_future_date(&mut tx, registry, by).await?;
    tx.commit().await?;
    let outcome = refresh(at, registry, by).await;
    let report = match &outcome {
        Ok(Some(problems)) => problems.join("; "),
        Ok(None) => String::new(),
        Err(error) => error.report(),
    };
    let report: String = report.chars().take(MAX_REPORT).collect();
    if !matches!(outcome, Ok(None)) || !registry.sync_error.is_empty() {
        let mut tx = at.db.begin();
        acloud_apps::registries::record_sync(&mut tx, registry, &report, by).await?;
        tx.commit().await?;
    }
    outcome.map(drop)
}

async fn refresh(
    at: &At<'_>,
    registry: &PluginRegistry,
    by: &By<'_>,
) -> Result<Option<Vec<String>>, SourceError> {
    let mut reading = Reading {
        client: client_for(at, (&registry.id, &registry.url)).await?,
        deadline: Instant::now() + TIME_LIMIT,
        left: BYTE_BUDGET,
    };
    let fetched = timeout_at(
        reading.deadline,
        reading.client.fetch_index_if_changed(
            &registry.url,
            &registry.public_key_ed25519,
            Some(&registry.etag),
        ),
    )
    .await
    .map_err(|_| SourceError::TooSlow)??;
    let FetchIndexResult::Updated { etag, index } = fetched else {
        return Ok(None);
    };
    let (index, mut problems) = index.with_sound_names();
    let (files, missing) = fetch_artwork(at, registry, &index, &mut reading).await?;
    problems.extend(missing);
    let etag = if problems.is_empty() { &etag } else { "" };
    let content = serde_json::to_value(&index)?;
    let read = ReadIndex {
        etag,
        content: &content,
        made_at: index.generated_at,
        withdrawn: &withdrawals(index.withdrawn),
        key_changes: &index.key_changes.iter().map(change).collect::<Vec<_>>(),
    };
    let mut tx = at.db.begin();
    acloud_apps::registries::keep_index(&mut tx, registry, &read, by).await?;
    acloud_apps::artwork::replace(&mut tx, &owner(&registry.id), &files, by).await?;
    tx.commit().await?;
    Ok((!problems.is_empty()).then_some(problems))
}

fn change(listed: &acloud_plugins::KeyChange) -> KeyChange {
    KeyChange {
        app: listed.id.clone(),
        from: listed.from.clone(),
        to: listed.to.clone(),
        is_signed: listed.signature.is_some(),
    }
}

pub(crate) fn changes_of(listed: &[acloud_plugins::KeyChange], app: &str) -> Vec<KeyChange> {
    listed
        .iter()
        .filter(|one| one.id == app)
        .map(change)
        .collect()
}

fn withdrawals(entries: Vec<WithdrawnEntry>) -> Vec<Withdrawal> {
    let each = entries.into_iter().flat_map(|entry| {
        let versions = entry
            .versions
            .map_or_else(|| vec![None], |all| all.into_iter().map(Some).collect());
        versions.into_iter().map(move |version| Withdrawal {
            app: entry.id.clone(),
            version,
            stops: entry.stops,
            reasons: entry.reasons.clone(),
        })
    });
    each.collect()
}

async fn fetch_artwork(
    at: &At<'_>,
    registry: &PluginRegistry,
    index: &RegistryIndex,
    reading: &mut Reading,
) -> Result<(Vec<PluginArtwork>, Vec<String>), SourceError> {
    let known =
        acloud_apps::artwork::list(&mut *at.db.connection().await?, &owner(&registry.id)).await?;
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
            match fetch_one(at, &registry.url, entry, (role, file), reading).await {
                Ok(fetched) => files.push(fetched),
                Err(reason) => problems.push(format!("{}: {reason}", entry.id)),
            }
        }
    }
    Ok((files, problems))
}

async fn fetch_one(
    at: &At<'_>,
    index_url: &str,
    entry: &RegistryPackageEntry,
    (role, file): (Role, &Artwork),
    reading: &mut Reading,
) -> Result<PluginArtwork, String> {
    reading.left = reading
        .left
        .checked_sub(file.size)
        .ok_or_else(|| format!("{}: the size budget of one sync is used up", file.path))?;
    let bytes = timeout_at(
        reading.deadline,
        reading.client.fetch_artwork(index_url, entry, role, file),
    )
    .await
    .map_err(|_| format!("{}: not loaded within the time limit", file.path))?
    .map_err(|error| error.to_string())?;
    store(at.blobs, &entry.id, file, bytes.into())
        .await
        .map_err(|error| error.to_string())
}

async fn store(
    blobs: &Blobs,
    app: &str,
    file: &Artwork,
    bytes: Bytes,
) -> Result<PluginArtwork, acloud_base::Error> {
    let chunk = Ok::<Bytes, std::io::Error>(bytes);
    let (stored, ()) = blobs.store(stream::iter([chunk]), None, ()).await?;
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

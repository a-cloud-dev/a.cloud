use acloud_api::PluginRegistryView;
use acloud_apps::{PluginRegistry, registries};
use acloud_base::Db;
use acloud_core::iam::By;
use acloud_plugins::{RegistryIndex, RegistryPackageEntry, require_public_key};
use serde_json::json;

use super::At;
use super::sync::{SourceError, sync};

const LONGEST_ID: usize = 48;

pub(crate) async fn sources(db: &Db) -> acloud_base::Result<Vec<PluginRegistryView>> {
    let rows = registries::list(&mut *db.connection().await?).await?;
    Ok(rows.iter().map(view).collect())
}

pub(crate) struct NewSource<'a> {
    pub(crate) name: &'a str,
    pub(crate) url: &'a str,
    pub(crate) key: &'a str,
}

pub(crate) async fn add_source(
    at: &At<'_>,
    by: &By<'_>,
    new: NewSource<'_>,
) -> Result<PluginRegistryView, SourceError> {
    let key = new.key.trim();
    require_public_key(key).map_err(|_| SourceError::Key)?;
    let wanted = PluginRegistry {
        id: id_of(new.name),
        name: new.name.trim().to_owned(),
        url: new.url.trim().to_owned(),
        public_key_ed25519: key.to_owned(),
        enabled: true,
        etag: String::new(),
        cached_index_json: json!({}),
        synced_at: None,
        sync_error: String::new(),
    };
    let mut tx = at.db.begin();
    let added = registries::add(&mut tx, &wanted, by).await?;
    tx.commit().await?;
    let failure = sync(at, &added, by).await.err();
    let now = source(at, &added.id).await.unwrap_or(added);
    let shown = view(&now);
    Ok(PluginRegistryView {
        sync_error: failure.map(|error| error.to_string()).or(shown.sync_error),
        ..shown
    })
}

pub(crate) async fn sync_source(at: &At<'_>, by: &By<'_>, id: &str) -> Result<(), SourceError> {
    let found = source(at, id).await?;
    require_public_key(&found.public_key_ed25519).map_err(|_| SourceError::Key)?;
    sync(at, &found, by).await
}

async fn source(at: &At<'_>, id: &str) -> Result<PluginRegistry, SourceError> {
    let all = registries::list(&mut *at.db.connection().await?).await?;
    let found = all.into_iter().find(|row| row.id == id);
    Ok(found.ok_or(acloud_base::Error::NotFound)?)
}

fn view(row: &PluginRegistry) -> PluginRegistryView {
    let plugin_count = u32::try_from(packages(row).len()).unwrap_or(0);
    PluginRegistryView {
        id: row.id.clone(),
        name: row.name.clone(),
        url: row.url.clone(),
        public_key_ed25519: row.public_key_ed25519.clone(),
        enabled: row.enabled,
        synced_at: row.synced_at,
        plugin_count,
        sync_error: Some(row.sync_error.clone()).filter(|error| !error.is_empty()),
        needs_key: row.needs_key(),
    }
}

fn packages(row: &PluginRegistry) -> Vec<RegistryPackageEntry> {
    if row.needs_key() {
        return Vec::new();
    }
    serde_json::from_value::<RegistryIndex>(row.cached_index_json.clone())
        .map(|index| index.packages)
        .unwrap_or_default()
}

fn id_of(name: &str) -> String {
    let dashed: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let id: String = dashed.trim_matches('-').chars().take(LONGEST_ID).collect();
    if id.is_empty() {
        "registry".to_owned()
    } else {
        id
    }
}

#[cfg(test)]
mod tests {
    use super::{LONGEST_ID, id_of};

    #[test]
    fn the_id_of_a_source_comes_from_its_name() {
        assert_eq!(id_of("  My Shop! "), "my-shop");
        assert_eq!(id_of("\u{e4}\u{f6}"), "registry");
        assert_eq!(id_of(&"a".repeat(80)).len(), LONGEST_ID);
    }
}

use acloud_api::{PluginRegistryView, RegistryTokenView};
use acloud_apps::index_age::{ListDate, list_dates, tell_silence};
use acloud_apps::registry_token::{self, TokenMark, token_marks};
use acloud_apps::{PluginRegistry, registries};
use acloud_base::secret::unix_now;
use acloud_people::By;
use acloud_plugins::{RegistryIndex, RegistryPackageEntry, require_public_key};
use serde_json::json;
use sqlx::PgConnection;

use super::At;
use super::sync::{SourceError, sync};
use super::token::sealed;

const LONGEST_ID: usize = 48;
const READ_AGAIN_SECONDS: i64 = 3_600;

pub async fn sources(c: &mut PgConnection) -> acloud_base::Result<Vec<PluginRegistryView>> {
    let rows = registries::list(c).await?;
    let marks = token_marks(c).await?;
    let dates = list_dates(c).await?;
    Ok(rows
        .iter()
        .map(|row| view(row, (marks.get(&row.id), dates.get(&row.id))))
        .collect())
}

pub struct NewSource<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub key: &'a str,
    pub token: Option<&'a str>,
}

pub async fn add_source(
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
    let token = new
        .token
        .map(|token| sealed(at, &wanted.url, token))
        .transpose()?;
    let mut tx = at.db.begin();
    let added = registries::add(&mut tx, &wanted, by).await?;
    if let Some(token) = token {
        registry_token::set_token(&mut tx, (&added.id, &added.url), &token, by).await?;
    }
    tx.commit().await?;
    let failure = sync(at, &added, by).await.err();
    let now = source(at, &added.id).await.unwrap_or(added);
    let mut connection = at.db.connection().await?;
    let marks = token_marks(&mut connection).await?;
    let dates = list_dates(&mut connection).await?;
    let shown = view(&now, (marks.get(&now.id), dates.get(&now.id)));
    Ok(PluginRegistryView {
        sync_error: failure.map(|error| error.report()).or(shown.sync_error),
        ..shown
    })
}

pub async fn sync_source(at: &At<'_>, by: &By<'_>, id: &str) -> Result<(), SourceError> {
    let found = source(at, id).await?;
    require_public_key(&found.public_key_ed25519).map_err(|_| SourceError::Key)?;
    sync(at, &found, by).await
}

pub async fn read_due_sources(
    at: &At<'_>,
    by: &By<'_>,
) -> Result<Vec<(String, SourceError)>, SourceError> {
    let all = registries::list(&mut *at.db.connection().await?).await?;
    let mut failed = Vec::new();
    for source in all.into_iter().filter(|row| is_due(row, unix_now())) {
        if let Err(error) = read_again(at, &source, by).await {
            let mut tx = at.db.begin();
            tell_silence(&mut tx, &source, by).await?;
            tx.commit().await?;
            failed.push((source.id, error));
        }
    }
    Ok(failed)
}

async fn read_again(at: &At<'_>, source: &PluginRegistry, by: &By<'_>) -> Result<(), SourceError> {
    sync(at, source, by).await?;
    let mut tx = at.db.begin();
    registries::still_current(&mut tx, source, by).await?;
    tx.commit().await?;
    Ok(())
}

fn is_due(row: &PluginRegistry, now: i64) -> bool {
    let is_old = row
        .synced_at
        .is_none_or(|at| at <= now - READ_AGAIN_SECONDS);
    row.enabled && !row.needs_key() && is_old
}

pub(crate) async fn source(at: &At<'_>, id: &str) -> Result<PluginRegistry, SourceError> {
    let all = registries::list(&mut *at.db.connection().await?).await?;
    let found = all.into_iter().find(|row| row.id == id);
    Ok(found.ok_or(acloud_base::Error::NotFound)?)
}

fn view(
    row: &PluginRegistry,
    (token, date): (Option<&TokenMark>, Option<&ListDate>),
) -> PluginRegistryView {
    let plugin_count = u32::try_from(packages(row).len()).unwrap_or(0);
    PluginRegistryView {
        id: row.id.clone(),
        name: row.name.clone(),
        url: row.url.clone(),
        public_key_ed25519: row.public_key_ed25519.clone(),
        enabled: row.enabled,
        synced_at: row.synced_at,
        list_made_at: date.map(|date| date.made_at),
        is_list_old: date.is_some_and(|date| date.is_old),
        plugin_count,
        sync_error: Some(row.sync_error.clone()).filter(|error| !error.is_empty()),
        needs_key: row.needs_key(),
        token: token.map(|mark| RegistryTokenView {
            set_at: mark.set_at,
            set_by: mark.set_by.clone(),
        }),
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

use acloud_base::Result;
use acloud_rights::DEVICE_STORE_CAPABILITY;
use sqlx::{FromRow, PgConnection};

use super::DEFAULT_COMPONENT_SCOPE;
use super::model::InstalledPlugin;

pub async fn installed(c: &mut PgConnection) -> Result<Vec<InstalledPlugin>> {
    let rows = sqlx::query_as::<_, InstalledPlugin>(
        "SELECT id, version, source_registry_id, runtime, manifest_json, \
                package_blob_hash, package_sha256, enabled, status, last_error, \
                installed_by, installed_at, updated_at \
         FROM plugins ORDER BY id ASC",
    )
    .fetch_all(c)
    .await?;
    Ok(rows)
}

pub async fn installed_app(c: &mut PgConnection, id: &str) -> Result<Option<InstalledPlugin>> {
    let row = sqlx::query_as::<_, InstalledPlugin>(
        "SELECT id, version, source_registry_id, runtime, manifest_json, \
                package_blob_hash, package_sha256, enabled, status, last_error, \
                installed_by, installed_at, updated_at \
         FROM plugins WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(c)
    .await?;
    Ok(row)
}

#[derive(Debug, FromRow)]
pub struct DeviceStoreRight {
    pub installed_at: i64,
    pub is_permitted: bool,
}

pub async fn device_store(c: &mut PgConnection, app: &str) -> Result<Option<DeviceStoreRight>> {
    Ok(sqlx::query_as(include_str!("../sql/device_store.sql"))
        .bind(DEFAULT_COMPONENT_SCOPE)
        .bind(app)
        .bind(DEVICE_STORE_CAPABILITY)
        .fetch_optional(c)
        .await?)
}

pub async fn shown_name(c: &mut PgConnection, app: &str, language: &str) -> Result<Option<String>> {
    let found = installed_app(c, app).await?;
    let named =
        |app: &InstalledPlugin| shown_name_in(&app.manifest_json, language).map(str::to_owned);
    Ok(found.as_ref().and_then(named))
}

pub fn shown_name_in<'a>(manifest: &'a serde_json::Value, language: &str) -> Option<&'a str> {
    let listed = manifest["names"][language].as_str();
    listed.or_else(|| manifest["name"].as_str())
}

#[cfg(test)]
mod name_tests {
    use super::shown_name_in;

    #[test]
    fn an_app_is_called_by_its_listing_in_the_language_and_else_by_its_name() {
        let manifest = serde_json::json!({"name": "Notes", "names": {"de": "Notizen"}});
        assert_eq!(shown_name_in(&manifest, "de"), Some("Notizen"));
        assert_eq!(shown_name_in(&manifest, "en"), Some("Notes"));
        assert_eq!(shown_name_in(&serde_json::json!({}), "en"), None);
    }
}

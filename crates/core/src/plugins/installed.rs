use sqlx::PgConnection;

use crate::error::Result;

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

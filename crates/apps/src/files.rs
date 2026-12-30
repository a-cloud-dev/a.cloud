use sqlx::PgConnection;

use acloud_base::Result;
use acloud_files::blobs::hold;

use super::artifacts::ComponentArtifact;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageFile {
    pub path: String,
    pub size: i64,
    pub blob_hash: String,
}

pub(super) async fn store_files(
    tx: &mut PgConnection,
    of: ComponentArtifact<'_>,
    files: &[PackageFile],
) -> Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let hashes: Vec<&str> = files.iter().map(|file| file.blob_hash.as_str()).collect();
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let sizes: Vec<i64> = files.iter().map(|file| file.size).collect();
    hold(tx, &hashes).await?;
    sqlx::query(
        "INSERT INTO plugin_component_files (plugin_id, digest, path, size, blob_hash)
         SELECT $1, $2, * FROM unnest($3::text[], $4::bigint[], $5::text[])",
    )
    .bind(of.plugin_id)
    .bind(of.digest)
    .bind(paths)
    .bind(sizes)
    .bind(hashes)
    .execute(tx)
    .await?;
    Ok(())
}

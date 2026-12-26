use acloud_base::{Error, Result, Tx};
use sqlx::PgConnection;

const SHOW: &str = "SELECT CASE WHEN $3 THEN large ELSE small END FROM node_previews
    WHERE node_id = $1 AND version = $2";
const KEEP: &str = "INSERT INTO node_previews (node_id, version, small, large)
    SELECT id, etag, $3, $4 FROM nodes WHERE id = $1 AND etag = $2 AND trashed_at IS NULL
    ON CONFLICT (node_id) DO UPDATE
    SET version = EXCLUDED.version, small = EXCLUDED.small, large = EXCLUDED.large";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Previews {
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Large,
}

pub async fn show(
    c: &mut PgConnection,
    node: i64,
    etag: &str,
    size: Size,
) -> Result<Option<Vec<u8>>> {
    Ok(sqlx::query_scalar(SHOW)
        .bind(node)
        .bind(etag)
        .bind(size == Size::Large)
        .fetch_optional(c)
        .await?)
}

pub async fn keep(tx: &mut Tx, node: i64, etag: &str, previews: &Previews) -> Result<()> {
    let kept = sqlx::query(KEEP)
        .bind(node)
        .bind(etag)
        .bind(&previews.small)
        .bind(&previews.large)
        .execute(tx.conn().await?)
        .await?;
    if kept.rows_affected() == 0 {
        return Err(Error::Changed);
    }
    Ok(())
}

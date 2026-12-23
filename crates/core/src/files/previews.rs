use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use super::Files;
use crate::{Error, Result};

const KEEP: &str = "INSERT INTO node_previews (node_id, version, small, large)
    SELECT id, etag, $3, $4 FROM nodes WHERE id = $1 AND etag = $2 AND trashed_at IS NULL
    ON CONFLICT (node_id) DO UPDATE
    SET version = EXCLUDED.version, small = EXCLUDED.small, large = EXCLUDED.large";
const SHOWN: &str = "SELECT CASE WHEN $3 THEN large ELSE small END FROM node_previews
    WHERE node_id = $1 AND version = $2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Previews {
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

pub trait PreviewPainter: Send + Sync {
    fn paint<'a>(
        &'a self,
        picture: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>>;
}

impl Files {
    pub async fn preview(
        &self,
        node: i64,
        version: &str,
        is_large: bool,
    ) -> Result<Option<Vec<u8>>> {
        Ok(sqlx::query_scalar(SHOWN)
            .bind(node)
            .bind(version)
            .bind(is_large)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn keep_preview(
        &self,
        node: i64,
        version: &str,
        previews: Previews,
    ) -> Result<()> {
        let kept = sqlx::query(KEEP)
            .bind(node)
            .bind(version)
            .bind(previews.small)
            .bind(previews.large)
            .execute(&self.db)
            .await?;
        if kept.rows_affected() == 0 {
            return Err(Error::Changed);
        }
        Ok(())
    }
}

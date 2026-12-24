use std::collections::HashMap;

use serde::Serialize;

use super::fuse::Fused;
use super::{Kind, Search};
use crate::Result;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Target {
    None,
    File { parent: Option<i64>, folder: bool },
}

fn ids_of(verified: &[Fused], kind: Kind) -> Vec<i64> {
    verified
        .iter()
        .filter(|f| f.kind == kind.code())
        .map(|f| f.ref_id)
        .collect()
}

impl Search {
    pub(super) async fn targets(&self, verified: &[Fused]) -> Result<HashMap<(i16, i64), Target>> {
        let file_ids = ids_of(verified, Kind::File);
        Ok(self.file_targets(&file_ids).await?.into_iter().collect())
    }

    async fn file_targets(&self, ids: &[i64]) -> Result<Vec<((i16, i64), Target)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<(i64, Option<i64>, bool)> =
            sqlx::query_as("SELECT id, parent_id, is_dir FROM nodes WHERE id = ANY($1)")
                .bind(ids)
                .fetch_all(&self.db)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(id, parent, folder)| ((Kind::File.code(), id), Target::File { parent, folder }))
            .collect())
    }
}

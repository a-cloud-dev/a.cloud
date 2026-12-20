use sqlx::PgConnection;

use super::{Files, Node};
use crate::iam::catalogue::{OFFICE_EDIT, OFFICE_VIEW};
use crate::iam::{Kind, Resource};
use crate::{Error, Result};

const MAX_SNAPSHOT: usize = 8 * 1024 * 1024;
const MAX_BATCH: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct DesignCheckpoint {
    pub seq: i64,
    pub authority_state: Vec<u8>,
    pub latest_batch: Vec<u8>,
}

impl DesignCheckpoint {
    pub(super) fn validate(&self) -> Result<()> {
        if self.seq <= 0
            || !(1..=MAX_SNAPSHOT).contains(&self.authority_state.len())
            || !(1..=MAX_BATCH).contains(&self.latest_batch.len())
        {
            return Err(Error::invalid("checkpoint", "invalid_design_checkpoint"));
        }
        Ok(())
    }
}

pub(super) fn require_native(node: &Node) -> Result<()> {
    if node
        .name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("figcraft"))
        && !node.is_dir
        && node.trashed_at.is_none()
    {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

impl Files {
    pub(super) async fn require_design_access(
        &self,
        user: i64,
        file: i64,
        edit: bool,
    ) -> Result<()> {
        self.iam
            .require(
                user,
                if edit { OFFICE_EDIT } else { OFFICE_VIEW },
                Resource {
                    kind: Kind::Node,
                    id: file,
                },
            )
            .await
    }

    pub async fn design_checkpoint(
        &self,
        user: i64,
        file: i64,
        etag: &str,
    ) -> Result<Option<DesignCheckpoint>> {
        let locked = self.begin_locked(user, &[file]).await?;
        let held = locked.get(file)?;
        held.require(super::Permissions::READ)?;
        self.require_design_access(user, file, false).await?;
        require_native(&held.node)?;
        if !held.is_reachable || held.node.etag != etag {
            return Err(Error::Changed);
        }
        let mut tx = locked.tx;
        let found = sqlx::query_as(
            "SELECT seq, authority_state, latest_batch
             FROM design_checkpoints WHERE node_id = $1 AND drive_etag = $2",
        )
        .bind(file)
        .bind(etag)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(found)
    }
}

pub(super) async fn save(
    conn: &mut PgConnection,
    prior: &Node,
    revised: &Node,
    state: &DesignCheckpoint,
) -> Result<()> {
    let previous: Option<i64> = sqlx::query_scalar(
        "SELECT seq FROM design_checkpoints WHERE node_id = $1 AND drive_etag = $2 FOR UPDATE",
    )
    .bind(prior.id)
    .bind(&prior.etag)
    .fetch_optional(&mut *conn)
    .await?;
    if previous.unwrap_or_default().checked_add(1) != Some(state.seq) {
        return Err(Error::Changed);
    }
    sqlx::query(
        "INSERT INTO design_checkpoints (node_id, drive_etag, seq, authority_state, latest_batch)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (node_id) DO UPDATE SET drive_etag = EXCLUDED.drive_etag,
             seq = EXCLUDED.seq, authority_state = EXCLUDED.authority_state,
             latest_batch = EXCLUDED.latest_batch",
    )
    .bind(revised.id)
    .bind(&revised.etag)
    .bind(state.seq)
    .bind(&state.authority_state)
    .bind(&state.latest_batch)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

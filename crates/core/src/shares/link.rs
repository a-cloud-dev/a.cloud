use std::sync::LazyLock;

use super::rows::{self, ShareRow};
use super::{Share, Shares};
use crate::files::rows::EntryRow;
use crate::files::sql::assemble;
use crate::files::{Crumb, Entry};
use crate::secret::unix_now;
use crate::{Error, Result};
use acloud_people::passwords::verify_hash;

static WALK: LazyLock<String> =
    LazyLock::new(|| assemble(include_str!("../../sql/shares/link_walk.sql")));

static CHILDREN: LazyLock<String> =
    LazyLock::new(|| assemble(include_str!("../../sql/shares/link_children.sql")));

static NODE: LazyLock<String> =
    LazyLock::new(|| assemble(include_str!("../../sql/shares/link_node.sql")));

static FOUND: LazyLock<String> =
    LazyLock::new(|| assemble(include_str!("../../sql/shares/link_find.sql")));

const PASSWORD: &str = include_str!("../../sql/shares/link_password.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundInLink {
    pub entry: Entry,
    pub crumbs: Vec<Crumb>,
}

#[derive(sqlx::FromRow)]
struct FoundRow {
    #[sqlx(flatten)]
    row: EntryRow,
    trail_ids: Vec<i64>,
    trail_names: Vec<String>,
}

impl FoundRow {
    fn into_found(self) -> FoundInLink {
        let trail = self.trail_ids.into_iter().zip(self.trail_names);
        FoundInLink {
            entry: self.row.into_entry(),
            crumbs: trail.map(|(id, name)| Crumb { id, name }).collect(),
        }
    }
}

impl Shares {
    async fn require_link_allowed(&self, token: &str) -> Result<()> {
        let shared: Option<(i64, i64)> =
            sqlx::query_as("SELECT sharer_id, node_id FROM shares WHERE token = $1")
                .bind(token)
                .fetch_optional(&self.db)
                .await?;
        let Some((sharer, node)) = shared else {
            return Ok(());
        };
        if !self.files.unreadable(sharer, &[node]).await?.is_empty() {
            return Err(Error::NotFound);
        }
        let decision = self
            .iam
            .decide(
                sharer,
                crate::iam::catalogue::SHARE_LINK,
                crate::iam::Resource::SYSTEM,
            )
            .await?;
        if decision.allowed || decision.hidden {
            Ok(())
        } else {
            Err(Error::NotFound)
        }
    }

    pub async fn open_link(&self, token: &str) -> Result<Share> {
        self.require_link_allowed(token).await?;
        let row: ShareRow = sqlx::query_as(rows::OPEN_LINK.as_str())
            .bind(token)
            .bind(unix_now())
            .fetch_one(&self.db)
            .await?;
        row.into_share()
    }

    pub async fn verify_link_password(
        &self,
        token: &str,
        password: &str,
        client: &str,
    ) -> Result<()> {
        self.require_link_allowed(token).await?;
        let reservation = self
            .attempts
            .reserve(&format!(
                "link|{client}|{}",
                token.chars().take(64).collect::<String>()
            ))
            .await?;
        let hash: Option<String> = sqlx::query_scalar(PASSWORD)
            .bind(token)
            .bind(unix_now())
            .fetch_one(&self.db)
            .await?;
        let is_valid = match hash {
            None => true,
            Some(hash) => verify_hash(password.to_owned(), hash).await?,
        };
        if !is_valid {
            return Err(Error::Unauthorized);
        }
        self.attempts.refund(&reservation).await
    }

    pub async fn link_entry(&self, token: &str, path: &[String]) -> Result<Entry> {
        self.require_link_allowed(token).await?;
        let row: EntryRow = sqlx::query_as(WALK.as_str())
            .bind(token)
            .bind(unix_now())
            .bind(path)
            .fetch_one(&self.db)
            .await?;
        Ok(row.into_entry())
    }

    pub async fn link_find(&self, token: &str, node_id: i64) -> Result<FoundInLink> {
        self.require_link_allowed(token).await?;
        let row: FoundRow = sqlx::query_as(FOUND.as_str())
            .bind(token)
            .bind(unix_now())
            .bind(node_id)
            .fetch_one(&self.db)
            .await?;
        Ok(row.into_found())
    }

    pub async fn link_children(&self, token: &str, node_id: i64) -> Result<Vec<Entry>> {
        self.require_link_allowed(token).await?;
        let rows: Vec<EntryRow> = sqlx::query_as(CHILDREN.as_str())
            .bind(token)
            .bind(unix_now())
            .bind(node_id)
            .fetch_all(&self.db)
            .await?;
        if rows.is_empty() {
            let _: EntryRow = sqlx::query_as(NODE.as_str())
                .bind(token)
                .bind(unix_now())
                .bind(node_id)
                .fetch_one(&self.db)
                .await?;
        }
        Ok(rows.into_iter().map(EntryRow::into_entry).collect())
    }
}

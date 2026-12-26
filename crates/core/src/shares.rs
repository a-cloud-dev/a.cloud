use acloud_base::{Attempts, Ctx, Db, only};
use acloud_files::{Which, find};
use sqlx::PgPool;

mod link;
mod policy;
mod prune;
mod rows;
mod write;

pub use link::FoundInLink;
pub(crate) use policy::{
    LINK_EXPIRY, LINK_PASSWORD, LINKS_ON, link_expiry_days, link_needs_password, links_are_enabled,
};

use crate::files::{Files, Permissions};
use crate::secret::unix_now;
use crate::users::User;
use crate::{Error, Result};
use acloud_people::groups::Group;

use rows::ShareRow;

const GUESSES: Attempts = Attempts::new(10, 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grantee {
    User(User),
    Group(Group),
    Link { token: String, has_password: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub id: i64,
    pub node_id: i64,
    pub sharer_id: i64,
    pub grantee: Grantee,
    pub permissions: Permissions,
    pub expires_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewGrantee {
    User(i64),
    Group(i64),
    Link,
}

#[derive(Clone, Debug)]
pub struct ShareTerms {
    pub permissions: Permissions,
    pub expires_at: Option<i64>,
    pub password: PasswordChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordChange {
    Keep,
    Clear,
    Set(String),
}

#[derive(Clone)]
pub struct Shares {
    db: PgPool,
    files: Files,
    base: Db,
    iam: crate::iam::Iam,
}

impl Shares {
    pub(crate) fn new(db: PgPool, files: Files, iam: crate::iam::Iam) -> Self {
        Self {
            iam,
            base: Db::new(db.clone()),
            db,
            files,
        }
    }

    pub async fn of_node(&self, user_id: i64, node_id: i64) -> Result<Vec<Share>> {
        let mut c = self.base.connection().await?;
        let ctx = Ctx::person(user_id, &self.iam);
        only(find(&mut c, &ctx, Which::Ids(&[node_id])).await?)?;
        drop(c);
        let rows: Vec<ShareRow> = sqlx::query_as(rows::OF_NODE.as_str())
            .bind(user_id)
            .bind(node_id)
            .fetch_all(&self.db)
            .await?;
        rows.into_iter().map(ShareRow::into_share).collect()
    }

    pub async fn given_by(&self, user_id: i64) -> Result<Vec<Share>> {
        let rows: Vec<ShareRow> = sqlx::query_as(rows::GIVEN_BY.as_str())
            .bind(user_id)
            .fetch_all(&self.db)
            .await?;
        rows.into_iter().map(ShareRow::into_share).collect()
    }

    pub async fn find(&self, user_id: i64, share_id: i64) -> Result<Share> {
        let row: ShareRow = sqlx::query_as(rows::FIND.as_str())
            .bind(user_id)
            .bind(share_id)
            .fetch_one(&self.db)
            .await?;
        row.into_share()
    }

    pub async fn sweep_expired(&self) -> Result<u64> {
        crate::batches::drain(|| prune::expire_batch(&self.db)).await
    }

    pub async fn leave(&self, user_id: i64, node_id: i64) -> Result<()> {
        let mut locked = self.files.begin_locked(user_id, &[node_id]).await?;
        locked.get(node_id)?.require(Permissions::READ)?;
        prune::leave_in(&mut locked.tx, user_id, node_id).await?;
        locked.tx.commit().await?;
        Ok(())
    }
}

pub(crate) fn validate_terms(terms: &ShareTerms) -> Result<()> {
    if !terms.permissions.allows(Permissions::READ) {
        return Err(Error::invalid("permissions", "a share must allow reading"));
    }
    if terms.expires_at.is_some_and(|at| at <= unix_now()) {
        return Err(Error::invalid(
            "expires_at",
            "the expiry must be in the future",
        ));
    }
    Ok(())
}

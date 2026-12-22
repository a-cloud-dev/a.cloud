use super::{Access, Collection, Collections, Kind};
use crate::secret::unix_now;
use crate::{Error, Result};

use super::roles::{Role, home_uri};
const SHARED_WITH: &str = include_str!("../../sql/sharing/shared_with.sql");
const OF_COLLECTION: &str = include_str!("../../sql/sharing/of_collection.sql");
const UPSERT_USER: &str = include_str!("../../sql/sharing/upsert_user.sql");
const UPSERT_GROUP: &str = include_str!("../../sql/sharing/upsert_group.sql");
const FIND: &str = include_str!("../../sql/sharing/find.sql");
const DELETE: &str = include_str!("../../sql/sharing/delete.sql");
const LEAVE: &str = include_str!("../../sql/sharing/leave.sql");
const USER_BY_NAME: &str = include_str!("../../sql/sharing/user_by_name.sql");
const USER_ACTIVE: &str = include_str!("../../sql/sharing/user_active.sql");
const GROUP_EXISTS: &str = include_str!("../../sql/sharing/group_exists.sql");
const MAX_SHARES: usize = 200;

#[derive(sqlx::FromRow)]
struct SharedRow {
    #[sqlx(flatten)]
    collection: Collection,
    owner_username: String,
    owner_display_name: String,
    role: String,
}

#[derive(Clone, Debug)]
pub struct SharedWith {
    pub collection: Collection,
    pub owner_username: String,
    pub owner_display_name: String,
    pub role: Role,
    pub home_uri: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grantee {
    User {
        id: i64,
        username: String,
        display_name: String,
    },
    Group {
        id: i64,
        name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareEntry {
    pub id: i64,
    pub grantee: Grantee,
    pub role: Role,
}

#[derive(sqlx::FromRow)]
struct EntryRow {
    id: i64,
    role: String,
    user_id: Option<i64>,
    group_id: Option<i64>,
    username: Option<String>,
    display_name: Option<String>,
    group_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ShareRow {
    collection_id: i64,
    role: String,
    user_id: Option<i64>,
}

impl Collections {
    pub async fn shared_with(&self, actor: i64, kind: Kind) -> Result<Vec<SharedWith>> {
        let rows: Vec<SharedRow> = sqlx::query_as(SHARED_WITH)
            .bind(actor)
            .bind(kind.as_str())
            .fetch_all(self.pool())
            .await?;
        let mut found: Vec<SharedWith> = Vec::new();
        for row in rows {
            let Some(role) = Role::parse(&row.role) else {
                continue;
            };
            let home = home_uri(&row.collection.uri, &row.owner_username);
            match found
                .iter_mut()
                .find(|known| known.collection.id == row.collection.id)
            {
                Some(known) => known.role = known.role.max(role),
                None => found.push(SharedWith {
                    collection: row.collection,
                    owner_username: row.owner_username,
                    owner_display_name: row.owner_display_name,
                    role,
                    home_uri: home,
                }),
            }
        }
        found.retain(|entry| !(kind == Kind::AddressBook && entry.role == Role::Busy));
        Ok(found)
    }

    pub async fn shares_of(&self, actor: i64, kind: Kind, home: &str) -> Result<Vec<ShareEntry>> {
        let access = self.access(actor, kind, home).await?;
        if !access.grants.manage {
            return Err(Error::Forbidden);
        }
        let rows: Vec<EntryRow> = sqlx::query_as(OF_COLLECTION)
            .bind(access.collection.id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let grantee = match (row.user_id, row.group_id) {
                    (Some(id), _) => Grantee::User {
                        id,
                        username: row.username.unwrap_or_default(),
                        display_name: row.display_name.unwrap_or_default(),
                    },
                    (_, Some(id)) => Grantee::Group {
                        id,
                        name: row.group_name.unwrap_or_default(),
                    },
                    _ => return None,
                };
                Some(ShareEntry {
                    id: row.id,
                    grantee,
                    role: Role::parse(&row.role)?,
                })
            })
            .collect())
    }

    fn may_grant(access: &Access, role: Role) -> Result<()> {
        if role == Role::Owner
            || !access.grants.manage
            || (role == Role::Manage && access.role != Role::Owner)
        {
            return Err(Error::Forbidden);
        }
        Ok(())
    }

    async fn checked_grant(
        &self,
        actor: i64,
        kind: Kind,
        home: &str,
        role: Role,
    ) -> Result<Access> {
        let access = self.access(actor, kind, home).await?;
        Self::may_grant(&access, role)?;
        if kind == Kind::AddressBook && role == Role::Busy {
            return Err(Error::invalid(
                "role",
                "address books have no busy-only role",
            ));
        }
        Ok(access)
    }

    pub async fn share_with_user(
        &self,
        actor: i64,
        kind: Kind,
        home: &str,
        grantee: i64,
        role: Role,
    ) -> Result<i64> {
        let access = self.checked_grant(actor, kind, home, role).await?;
        if grantee == access.owner_id {
            return Err(Error::invalid("grantee", "the owner already has access"));
        }
        let active: Option<i64> = sqlx::query_scalar(USER_ACTIVE)
            .bind(grantee)
            .fetch_optional(self.pool())
            .await?;
        active.ok_or_else(|| Error::invalid("grantee", "unknown person"))?;
        self.limit(access.collection.id).await?;
        Ok(sqlx::query_scalar(UPSERT_USER)
            .bind(access.collection.id)
            .bind(grantee)
            .bind(role.as_str())
            .bind(unix_now())
            .fetch_one(self.pool())
            .await?)
    }

    pub async fn share_with_group(
        &self,
        actor: i64,
        kind: Kind,
        home: &str,
        group: i64,
        role: Role,
    ) -> Result<i64> {
        let access = self.checked_grant(actor, kind, home, role).await?;
        let known: Option<i64> = sqlx::query_scalar(GROUP_EXISTS)
            .bind(group)
            .fetch_optional(self.pool())
            .await?;
        known.ok_or_else(|| Error::invalid("grantee", "unknown group"))?;
        self.limit(access.collection.id).await?;
        Ok(sqlx::query_scalar(UPSERT_GROUP)
            .bind(access.collection.id)
            .bind(group)
            .bind(role.as_str())
            .bind(unix_now())
            .fetch_one(self.pool())
            .await?)
    }

    async fn limit(&self, collection_id: i64) -> Result<()> {
        let rows: Vec<EntryRow> = sqlx::query_as(OF_COLLECTION)
            .bind(collection_id)
            .fetch_all(self.pool())
            .await?;
        if rows.len() >= MAX_SHARES {
            return Err(Error::invalid("grantee", "too many shares"));
        }
        Ok(())
    }

    async fn share_row(&self, id: i64) -> Result<(ShareRow, Collection)> {
        let row: Option<ShareRow> = sqlx::query_as(FIND)
            .bind(id)
            .fetch_optional(self.pool())
            .await?;
        let row = row.ok_or(Error::NotFound)?;
        let collection: Option<Collection> = sqlx::query_as("SELECT id, owner_id, kind, uri, display_name, description, color, timezone, components, sync_seq, changes_floor, is_default, created_at FROM dav_collections WHERE id = $1")
            .bind(row.collection_id)
            .fetch_optional(self.pool())
            .await?;
        Ok((row, collection.ok_or(Error::NotFound)?))
    }

    pub async fn set_share_role(&self, actor: i64, share_id: i64, role: Role) -> Result<()> {
        let (row, collection) = self.share_row(share_id).await?;
        let acting = self
            .role_of(actor, &collection)
            .await?
            .ok_or(Error::NotFound)?;
        let current = Role::parse(&row.role).unwrap_or(Role::View);
        let is_allowed = acting.can_manage()
            && role != Role::Owner
            && (acting == Role::Owner || (role < Role::Manage && current < Role::Manage));
        if !is_allowed {
            return Err(Error::Forbidden);
        }
        if collection.kind == Kind::AddressBook.as_str() && role == Role::Busy {
            return Err(Error::invalid(
                "role",
                "address books have no busy-only role",
            ));
        }
        sqlx::query("UPDATE dav_shares SET role = $2 WHERE id = $1")
            .bind(share_id)
            .bind(role.as_str())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn unshare(&self, actor: i64, share_id: i64) -> Result<()> {
        let (row, collection) = self.share_row(share_id).await?;
        let acting = self
            .role_of(actor, &collection)
            .await?
            .ok_or(Error::NotFound)?;
        let current = Role::parse(&row.role).unwrap_or(Role::View);
        let is_own = row.user_id == Some(actor);
        if !(is_own || (acting.can_manage() && (acting == Role::Owner || current < Role::Manage))) {
            return Err(Error::Forbidden);
        }
        sqlx::query(DELETE)
            .bind(share_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn leave(&self, actor: i64, kind: Kind, home: &str) -> Result<()> {
        let access = self.access(actor, kind, home).await?;
        if access.owner_id == actor {
            return Err(Error::Forbidden);
        }
        let removed = sqlx::query(LEAVE)
            .bind(access.collection.id)
            .bind(actor)
            .execute(self.pool())
            .await?;
        if removed.rows_affected() == 0 {
            return Err(Error::Forbidden);
        }
        Ok(())
    }

    pub async fn user_by_name(&self, name: &str) -> Result<Option<crate::users::User>> {
        Ok(sqlx::query_as(USER_BY_NAME)
            .bind(name)
            .fetch_optional(self.pool())
            .await?)
    }
}

use super::roles::{Grants, Role, Target, split_home_uri};
use super::{Collection, Collections, Kind};
use crate::iam::catalogue::{ITEMS_READ, ITEMS_WRITE, SHARING_MANAGE};
use crate::iam::{Held, Kind as IamKind, Ladder, Resource};
use crate::{Error, Result};

const ROLES: &str = include_str!("../../sql/sharing/roles.sql");

#[derive(Clone, Debug)]
pub struct Access {
    pub owner_id: i64,
    pub collection: Collection,
    pub role: Role,
    pub grants: Grants,
    pub home_uri: String,
}

fn best(roles: &[String]) -> Option<Role> {
    roles.iter().filter_map(|text| Role::parse(text)).max()
}

impl Collections {
    async fn role_on(&self, collection_id: i64, user: i64) -> Result<Option<Role>> {
        let rows: Vec<String> = sqlx::query_scalar(ROLES)
            .bind(collection_id)
            .bind(user)
            .fetch_all(self.pool())
            .await?;
        Ok(best(&rows))
    }

    pub async fn role_of(&self, user: i64, collection: &Collection) -> Result<Option<Role>> {
        if collection.owner_id == user {
            return Ok(Some(Role::Owner));
        }
        self.role_on(collection.id, user).await
    }

    pub async fn access(&self, actor: i64, kind: Kind, home: &str) -> Result<Access> {
        let Some((uri, owner_name)) = split_home_uri(home) else {
            let collection = self.find(actor, kind, home).await?;
            let grants = self.grants(actor, collection.id, Role::Owner).await?;
            return Ok(Access {
                owner_id: actor,
                collection,
                role: Role::Owner,
                grants,
                home_uri: home.to_owned(),
            });
        };
        let owner: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM users WHERE lower(username) = lower($1) AND NOT is_disabled",
        )
        .bind(owner_name)
        .fetch_optional(self.pool())
        .await?;
        let owner = owner.filter(|id| *id != actor).ok_or(Error::NotFound)?;
        let collection = self.find(owner, kind, uri).await?;
        let role = self
            .role_on(collection.id, actor)
            .await?
            .ok_or(Error::NotFound)?;
        if kind == Kind::AddressBook && role == Role::Busy {
            return Err(Error::NotFound);
        }
        let grants = self.grants(actor, collection.id, role).await?;
        Ok(Access {
            owner_id: owner,
            collection,
            role,
            grants,
            home_uri: home.to_owned(),
        })
    }

    pub(super) async fn grants(&self, actor: i64, collection: i64, role: Role) -> Result<Grants> {
        let held = Held::at(Ladder::Collections, role.level(), None);
        let decisions = self
            .iam
            .decide_held(
                actor,
                &[ITEMS_READ, ITEMS_WRITE, SHARING_MANAGE],
                Resource {
                    kind: IamKind::Collection,
                    id: collection,
                },
                &held,
            )
            .await?;
        let allowed = |at: usize| decisions.get(at).is_some_and(|decision| decision.allowed);
        Ok(Grants {
            details: allowed(0),
            write: allowed(1),
            manage: allowed(2),
        })
    }

    pub async fn target(&self, user: i64, kind: Kind, home: &str) -> Result<Target> {
        let access = self.access(user, kind, home).await?;
        let owner_name = split_home_uri(home).map(|(_, name)| name.to_owned());
        Ok(Target {
            owner: access.owner_id,
            owner_name,
            uri: access.collection.uri,
            role: access.role,
            grants: access.grants,
            home: home.to_owned(),
        })
    }
}

pub(crate) async fn level_of(db: &sqlx::PgPool, collection: i64, user: i64) -> Result<i32> {
    let owner: Option<i64> =
        sqlx::query_scalar("SELECT owner_id FROM dav_collections WHERE id = $1")
            .bind(collection)
            .fetch_optional(db)
            .await?;
    let Some(owner) = owner else {
        return Ok(0);
    };
    if owner == user {
        return Ok(Role::Owner.level());
    }
    let rows: Vec<String> = sqlx::query_scalar(ROLES)
        .bind(collection)
        .bind(user)
        .fetch_all(db)
        .await?;
    Ok(best(&rows).map_or(0, Role::level))
}

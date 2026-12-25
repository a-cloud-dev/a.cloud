use std::collections::BTreeSet;

use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::{node_of, refused};
use crate::files::{Entry, Permissions};

const COVERING: &str = include_str!("../../../sql/plugins/covering_file_grants.sql");

#[derive(sqlx::FromRow)]
struct Covering {
    node_id: i64,
    person_id: i64,
    can_write: bool,
    given_at: i64,
}

pub(in crate::capabilities) struct Access {
    pub(super) grantor: i64,
    pub(super) since: i64,
    pub(super) entry: Entry,
    pub(super) viewer: i64,
    acting: Option<i64>,
    is_write_given: bool,
}

impl Access {
    pub(super) fn writes(&self, entry: &Entry) -> bool {
        let needed = if entry.node.is_dir {
            Permissions::CREATE
        } else {
            Permissions::UPDATE
        };
        self.acting.is_some() && self.is_write_given && entry.permissions.allows(needed)
    }

    pub(in crate::capabilities) fn is_writable(&self) -> bool {
        self.writes(&self.entry)
    }
}

impl Capabilities {
    pub(super) async fn seen(&self, person: i64, node: i64) -> CapabilityResult<Option<Entry>> {
        match self.files()?.find(person, node).await {
            Ok(entry) if entry.permissions.allows(Permissions::READ) => Ok(Some(entry)),
            Ok(_) => Ok(None),
            Err(crate::Error::NotFound | crate::Error::Forbidden) => Ok(None),
            Err(error) => Err(refused(error)),
        }
    }

    pub(in crate::capabilities) async fn opening(
        &self,
        invocation: &Invocation,
        file: &str,
        people: Vec<i64>,
    ) -> CapabilityResult<Vec<i64>> {
        let node = node_of(file)?;
        self.file_access(invocation, node).await?;
        let mut opening = BTreeSet::new();
        for person in people {
            if self.seen(person, node).await?.is_some() {
                opening.insert(person);
            }
        }
        Ok(opening.into_iter().collect())
    }

    pub(super) async fn file_access(
        &self,
        invocation: &Invocation,
        node: i64,
    ) -> CapabilityResult<Access> {
        let acting = match &invocation.principal {
            Principal::User(person) => Some(*person),
            Principal::Service(_) => None,
        };
        let holder = (invocation.tenant.as_str(), invocation.plugin.as_str());
        self.access_of(holder, acting, node).await
    }

    pub(in crate::capabilities) async fn access_of(
        &self,
        (tenant, plugin): (&str, &str),
        acting: Option<i64>,
        node: i64,
    ) -> CapabilityResult<Access> {
        let covering: Vec<Covering> = sqlx::query_as(COVERING)
            .bind(node)
            .bind(tenant)
            .bind(plugin)
            .bind(acting.is_none())
            .fetch_all(&self.db)
            .await?;
        let mut found: Option<Access> = None;
        for grant in covering {
            let Some(given) = self.seen(grant.person_id, grant.node_id).await? else {
                continue;
            };
            let Some(entry) = self.seen(grant.person_id, node).await? else {
                continue;
            };
            let is_write_given = grant.can_write
                && (given.permissions.allows(Permissions::UPDATE)
                    || given.permissions.allows(Permissions::CREATE));
            let viewer = acting.unwrap_or(grant.person_id);
            let entry = match acting {
                Some(person) if person != grant.person_id => self.seen(person, node).await?,
                _ => Some(entry),
            };
            let entry = entry.ok_or(CapabilityError::NotFound)?;
            let access = Access {
                grantor: grant.person_id,
                since: grant.given_at,
                entry,
                viewer,
                acting,
                is_write_given,
            };
            if is_write_given {
                return Ok(access);
            }
            found = found.or(Some(access));
        }
        found.ok_or(CapabilityError::NotFound)
    }
}

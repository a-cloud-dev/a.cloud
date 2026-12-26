use std::collections::HashMap;

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::capabilities::identity::asking;
use crate::capabilities::identity::require_user;
use crate::users::person_named;

const MAX_FOUND: u32 = 50;
const MAX_LOOKUP: usize = 200;
const MAX_MEMBERS: u32 = 200;
const MAX_TEXT: usize = 100;
const MAILTO: &str = "mailto:";

macro_rules! visible {
    () => {
        "NOT is_disabled AND NOT is_team"
    };
}

const FIND: &str = concat!(
    "SELECT is_group, id, name FROM (
    SELECT false AS is_group, id, display_name AS name FROM users
    WHERE ",
    visible!(),
    " AND (lower(display_name) LIKE $1 ESCAPE '\\' OR lower(username) LIKE $1 ESCAPE '\\')
    UNION ALL
    SELECT true, id, name FROM groups WHERE lower(name) LIKE $1 ESCAPE '\\') found
    ORDER BY lower(name), is_group, id LIMIT $2"
);
const LOOKUP: &str = concat!(
    "SELECT false AS is_group, id, display_name AS name FROM users
    WHERE id = ANY($1) AND ",
    visible!(),
    " UNION ALL
    SELECT true, id, name FROM groups WHERE id = ANY($2)
    ORDER BY 1, 2"
);
const ACCOUNTS: &str = concat!(
    "SELECT id, username FROM users WHERE id = ANY($1) AND ",
    visible!()
);
const MEMBERS: &str = concat!(
    "SELECT false, id, display_name FROM group_members JOIN users ON id = user_id
    WHERE group_id = $1 AND user_id > $2 AND ",
    visible!(),
    " ORDER BY user_id LIMIT $3"
);
const IS_THEIRS: &str =
    "SELECT is_admin OR EXISTS (SELECT 1 FROM group_members WHERE group_id = $1 AND user_id = $2),
    EXISTS (SELECT 1 FROM groups WHERE id = $1) FROM users WHERE id = $2";
const IS_GIVEN: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resource_shares
    WHERE group_id = $1 AND tenant = $2 AND plugin_id = $3), true";
const BY_ADDRESS: &str = concat!(
    "SELECT asked.place, users.id, display_name
    FROM unnest($1::text[], $2::bool[]) WITH ORDINALITY AS asked (address, is_mail, place)
    JOIN users ON users.id = ",
    person_named!("asked.address"),
    " AND (NOT asked.is_mail OR (email_confirmed AND lower(email) = lower(asked.address)))
    WHERE ",
    visible!()
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub is_group: bool,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyRef {
    pub is_group: bool,
    pub id: String,
}

fn party((is_group, id, name): (bool, i64, String)) -> Party {
    Party {
        is_group,
        id: id.to_string(),
        name,
    }
}

fn pattern(text: &str) -> String {
    let escaped = text
        .trim()
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn address(text: &str) -> (&str, bool) {
    let text = text.trim();
    match text.split_at_checked(MAILTO.len()) {
        Some((head, rest)) if head.eq_ignore_ascii_case(MAILTO) => (rest, true),
        _ => (text, false),
    }
}

fn require_few(asked: usize) -> CapabilityResult<()> {
    if asked > MAX_LOOKUP {
        return Err(CapabilityError::Limit(format!(
            "at most {MAX_LOOKUP} people and groups in one lookup"
        )));
    }
    Ok(())
}

impl Capabilities {
    pub async fn accounts(
        &self,
        invocation: &Invocation,
        people: &[String],
    ) -> CapabilityResult<Vec<Option<String>>> {
        require_user(&mut *self.db.acquire().await?, invocation).await?;
        require_few(people.len())?;
        let ids: Vec<Option<i64>> = people.iter().map(|id| id.parse().ok()).collect();
        let found: Vec<(i64, String)> = sqlx::query_as(ACCOUNTS)
            .bind(&ids)
            .fetch_all(&self.db)
            .await?;
        let names: HashMap<i64, String> = found.into_iter().collect();
        Ok(ids
            .iter()
            .map(|id| id.and_then(|id| names.get(&id).cloned()))
            .collect())
    }

    pub async fn parties_by_address(
        &self,
        invocation: &Invocation,
        addresses: &[String],
    ) -> CapabilityResult<Vec<Option<Party>>> {
        require_user(&mut *self.db.acquire().await?, invocation).await?;
        require_few(addresses.len())?;
        let (asked, is_mail): (Vec<&str>, Vec<bool>) =
            addresses.iter().map(|text| address(text)).unzip();
        let found: Vec<(i64, i64, String)> = sqlx::query_as(BY_ADDRESS)
            .bind(asked)
            .bind(is_mail)
            .fetch_all(&self.db)
            .await?;
        let mut people: HashMap<i64, Party> = found
            .into_iter()
            .map(|(place, id, name)| (place, party((false, id, name))))
            .collect();
        Ok((1..)
            .take(addresses.len())
            .map(|place| people.remove(&place))
            .collect())
    }

    pub async fn find_parties(
        &self,
        invocation: &Invocation,
        text: &str,
        limit: u32,
    ) -> CapabilityResult<Vec<Party>> {
        require_user(&mut *self.db.acquire().await?, invocation).await?;
        if text.len() > MAX_TEXT {
            return Err(CapabilityError::Limit("the text is too long".into()));
        }
        let found: Vec<(bool, i64, String)> = sqlx::query_as(FIND)
            .bind(pattern(text))
            .bind(i64::from(limit.min(MAX_FOUND)))
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(party).collect())
    }

    pub async fn lookup_parties(
        &self,
        invocation: &Invocation,
        wanted: &[PartyRef],
    ) -> CapabilityResult<Vec<Party>> {
        require_user(&mut *self.db.acquire().await?, invocation).await?;
        require_few(wanted.len())?;
        let of = |is_group: bool| -> Vec<i64> {
            wanted
                .iter()
                .filter(|one| one.is_group == is_group)
                .filter_map(|one| one.id.parse().ok())
                .collect()
        };
        let found: Vec<(bool, i64, String)> = sqlx::query_as(LOOKUP)
            .bind(of(false))
            .bind(of(true))
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(party).collect())
    }
    async fn require_group(
        &self,
        invocation: &Invocation,
        group: Option<i64>,
    ) -> CapabilityResult<i64> {
        let found: Option<(bool, bool)> =
            match asking(&mut *self.db.acquire().await?, invocation).await? {
                Some(person) => sqlx::query_as(IS_THEIRS).bind(group).bind(person),
                None => sqlx::query_as(IS_GIVEN)
                    .bind(group)
                    .bind(&invocation.tenant)
                    .bind(&invocation.plugin),
            }
            .fetch_optional(&self.db)
            .await?;
        match (found, group) {
            (Some((true, true)), Some(group)) => Ok(group),
            (Some((true, _)), _) => Err(CapabilityError::NotFound),
            _ => Err(CapabilityError::Denied),
        }
    }

    pub async fn group_members(
        &self,
        invocation: &Invocation,
        group: &str,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<Vec<Party>> {
        let group = self.require_group(invocation, group.parse().ok()).await?;
        let after: i64 = after
            .map_or(Ok(0), str::parse)
            .map_err(|_| CapabilityError::Invalid("after is not the id of a person".into()))?;
        let found: Vec<(bool, i64, String)> = sqlx::query_as(MEMBERS)
            .bind(group)
            .bind(after)
            .bind(i64::from(limit.min(MAX_MEMBERS)))
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(party).collect())
    }
}

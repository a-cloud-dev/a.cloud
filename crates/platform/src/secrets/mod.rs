mod admin;
mod connecting;
mod guesses;
mod keys;
mod signing;
mod vault;
pub(crate) mod wire;

pub use admin::{KeptSecret, NewSecret, hosts_of, kept_for};
pub use keys::{MadeKey, OwnKeys, made_by};
pub(crate) use vault::Vault;

use std::fmt;

use serde_json::json;
use sqlx::PgPool;

use self::connecting::allowed_place;
use self::signing::{long_enough, made_here, undeclared};
use crate::work::Effect;
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};

const HAS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3)
    OR EXISTS (SELECT 1 FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3)";
const COUNT_OTHERS: &str = "SELECT count(*) FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name <> $3 AND person_id IS NULL";
const COUNT_OTHERS_OF_PERSON: &str = "SELECT count(*) FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name <> $3 AND person_id = $4";
const IS_OF_ANOTHER: &str = "SELECT EXISTS (SELECT 1 FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3 AND person_id IS DISTINCT FROM $4)";
const IS_OF_ANOTHER_PERSON: &str = "SELECT EXISTS (SELECT 1 FROM plugin_secrets
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3 AND person_id <> $4)";
const IS_DECLARED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND coalesce(m.manifest_json -> 'secrets' ? $5, false))";
const DECLARED_HOST: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND (coalesce(m.manifest_json -> 'capabilities' -> 'http' ? $5, false)
        OR EXISTS (SELECT 1 FROM plugin_servers v
            JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
              AND g.capability = 'acloud:platform/servers' AND g.resource = ''
            WHERE v.tenant = $6 AND v.plugin_id = m.plugin_id
              AND $5 = CASE v.port WHEN 443 THEN v.host ELSE v.host || ':' || v.port END
              AND coalesce(m.manifest_json -> 'servers' ? v.need, false))))";
const IS_WITHDRAWN: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_refusals r
    WHERE (r.scope, r.plugin_id, r.kind, r.subject, r.object)
        = ($1, $3, 'permission', 'acloud:platform/secrets', ''))
    OR EXISTS (SELECT 1 FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND coalesce(m.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:platform/secrets', false)
      AND NOT EXISTS (SELECT 1 FROM plugin_component_grants g
          WHERE (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
            AND g.capability = 'acloud:platform/secrets' AND g.resource = ''))";

const MAX_NAME: usize = 64;
const MAX_VALUE: usize = 4096;
const MAX_SECRETS: i64 = 200;
const MAX_SECRETS_OF_PERSON: i64 = 20;

pub(crate) struct NewKey<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
    pub(crate) host: &'a str,
    pub(crate) person: Option<i64>,
}

pub(crate) struct Before {
    pub(crate) set: usize,
    pub(crate) is_removed: bool,
}

pub struct Secret(String);

pub struct OwnedSecret {
    pub secret: Secret,
    pub owner: Option<i64>,
}

impl Secret {
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

pub(crate) fn checked(name: &str) -> CapabilityResult<&str> {
    let is_named = !name.is_empty()
        && name.len() <= MAX_NAME
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-.:".contains(&byte)
        });
    if is_named {
        Ok(name)
    } else {
        Err(CapabilityError::Invalid(
            "a secret is named with a-z 0-9 _ - . : and at most 64 of them".into(),
        ))
    }
}

pub(crate) fn checked_value(value: &str) -> CapabilityResult<&str> {
    let is_one_line =
        !value.is_empty() && value.len() <= MAX_VALUE && !value.chars().any(char::is_control);
    if is_one_line {
        Ok(value)
    } else {
        Err(CapabilityError::Invalid(
            "a secret is one line of at most 4096 bytes".into(),
        ))
    }
}

pub(crate) fn of_another() -> CapabilityError {
    CapabilityError::Conflict("this secret belongs to somebody else: take another name".into())
}

#[derive(Clone)]
pub struct Secrets {
    db: PgPool,
    vault: Vault,
}

impl Secrets {
    pub(crate) const fn new(db: PgPool, vault: Vault) -> Self {
        Self { db, vault }
    }

    pub(crate) async fn removal(&self, by: &Invocation, name: &str) -> CapabilityResult<Effect> {
        let name = checked(name)?;
        let person = match by.principal {
            Principal::User(person) => Some(person),
            Principal::Service(_) => None,
        };
        let is_of_another: bool = sqlx::query_scalar(IS_OF_ANOTHER_PERSON)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(person)
            .fetch_one(&self.db)
            .await?;
        if is_of_another {
            return Err(of_another());
        }
        let payload = json!({ "by": person });
        let name = Some(name.to_owned());
        Ok(Effect::new("secret-remove", "secret", name, payload))
    }

    pub(crate) async fn sealed(
        &self,
        by: &Invocation,
        new: &NewKey<'_>,
        before: &Before,
    ) -> CapabilityResult<Effect> {
        let name = checked(new.name)?;
        let value = checked_value(new.value)?;
        let host = self.place_of(by, new).await?;
        self.require_owned(by, new, before.is_removed).await?;
        let most = self.require_room(by, new, before.set).await?;
        let sealed = self.vault.seal(value)?;
        let payload = json!({ "sealed": sealed, "host": host, "person": new.person, "most": most });
        let key = Some(name.to_owned());
        Ok(Effect::new("secret-set", "secret", key, payload))
    }

    async fn require_owned(
        &self,
        by: &Invocation,
        new: &NewKey<'_>,
        is_removed: bool,
    ) -> CapabilityResult<()> {
        let mut c = self.db.acquire().await?;
        let is_given_up = is_removed && matches!(by.principal, Principal::User(_));
        let is_kept: bool = !is_given_up
            && sqlx::query_scalar(IS_OF_ANOTHER)
                .bind(&by.tenant)
                .bind(&by.plugin)
                .bind(new.name)
                .bind(new.person)
                .fetch_one(&mut *c)
                .await?;
        let is_reserved: bool = new.person.is_some()
            && sqlx::query_scalar(IS_DECLARED)
                .bind(&by.scope)
                .bind(by.generation)
                .bind(&by.plugin)
                .bind(&by.digest)
                .bind(new.name)
                .fetch_one(&mut *c)
                .await?;
        if is_kept || is_reserved {
            return Err(of_another());
        }
        Ok(())
    }

    async fn require_room(
        &self,
        by: &Invocation,
        new: &NewKey<'_>,
        pending: usize,
    ) -> CapabilityResult<i64> {
        let (statement, most) = match new.person {
            Some(_) => (COUNT_OTHERS_OF_PERSON, MAX_SECRETS_OF_PERSON),
            None => (COUNT_OTHERS, MAX_SECRETS),
        };
        let mut counting = sqlx::query_scalar(statement)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(new.name);
        if let Some(person) = new.person {
            counting = counting.bind(person);
        }
        let others: i64 = counting.fetch_one(&self.db).await?;
        let pending = i64::try_from(pending).unwrap_or(i64::MAX);
        if others.saturating_add(pending) < most {
            return Ok(most);
        }
        Err(CapabilityError::Limit(match new.person {
            Some(_) => "20 secrets of one person at most".into(),
            None => "200 secrets at most".into(),
        }))
    }

    async fn place_of(&self, by: &Invocation, new: &NewKey<'_>) -> CapabilityResult<String> {
        let &NewKey {
            name, value, host, ..
        } = new;
        let signing = self.declared(by, name).await?;
        if signing.as_ref().is_some_and(|key| key.is_own) {
            return Err(made_here(name));
        }
        if host.is_empty() {
            if new.person.is_some() {
                return Err(CapabilityError::Invalid(
                    "a secret of a person belongs to a server".into(),
                ));
            }
            signing.ok_or_else(|| undeclared(name))?;
            long_enough(value)?;
            return Ok(String::new());
        }
        if signing.is_some() {
            return Err(CapabilityError::Invalid(
                "a signing key has no server: set it without one".into(),
            ));
        }
        let mut c = self.db.acquire().await?;
        if let Some(place) = allowed_place(&mut c, by, host).await? {
            return Ok(place);
        }
        let is_declared: bool = sqlx::query_scalar(DECLARED_HOST)
            .bind(&by.scope)
            .bind(by.generation)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(host)
            .bind(&by.tenant)
            .fetch_one(&mut *c)
            .await?;
        if is_declared {
            Ok(host.to_owned())
        } else {
            Err(CapabilityError::Invalid(
                "a secret belongs to a server of this plugin".into(),
            ))
        }
    }

    pub async fn has(&self, by: &Invocation, name: &str) -> CapabilityResult<bool> {
        Ok(sqlx::query_scalar(HAS)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(checked(name)?)
            .fetch_one(&self.db)
            .await?)
    }

    pub(crate) async fn require_not_withdrawn(&self, by: &Invocation) -> CapabilityResult<()> {
        let is_withdrawn: bool = sqlx::query_scalar(IS_WITHDRAWN)
            .bind(&by.scope)
            .bind(by.generation)
            .bind(&by.plugin)
            .bind(&by.digest)
            .fetch_one(&self.db)
            .await?;
        if is_withdrawn {
            return Err(CapabilityError::Denied);
        }
        Ok(())
    }

    pub async fn open(&self, by: &Invocation, name: &str, host: &str) -> CapabilityResult<Secret> {
        let key = (by.tenant.as_str(), by.plugin.as_str(), checked(name)?);
        let found = self.opened(key, host).await?;
        let found = found.ok_or(CapabilityError::Denied)?;
        if found.owner.is_some() {
            self.require_keeping(&by.scope, &by.plugin).await?;
        }
        Ok(found.secret)
    }
}

use std::collections::BTreeSet;

use acloud_base::audit::append;
use acloud_base::secret::{digest, random_token, unix_now};
use acloud_base::{Actor, Error, Result, Tx};
use sqlx::PgConnection;

use super::{Ability, KEY_PREFIX, LONGEST_DAYS, ManagerKey, abilities, is_short_name};
use crate::By;

const SECRET_LENGTH: usize = 48;
const LONGEST_REASON: usize = 300;
const MOST_NAMES: usize = 64;
const SECONDS_PER_DAY: i64 = 86_400;

const MAKE_MANAGER: &str = "INSERT INTO app_managers (id, made_by, made_at) VALUES ($1, $2, $3)
    ON CONFLICT (id) DO NOTHING";
const MAKE_KEY: &str = "INSERT INTO app_manager_keys
    (manager_id, name, key_hash, abilities, networks, apps, made_by, made_at, expires_at,
     takes_over)
    VALUES ($1, $2, $3, $4, $5::text[]::cidr[], $6, $7, $8, $9, $10) RETURNING id";
const END_KEY: &str = "UPDATE app_manager_keys SET ended_at = $2, ended_why = 'revoked'
    WHERE id = $1 AND ended_at IS NULL RETURNING manager_id, name";
const END_ALL: &str = "UPDATE app_manager_keys SET ended_at = $1, ended_why = 'restore'
    WHERE ended_at IS NULL";
const OPEN: &str = "UPDATE app_manager_keys k SET last_used_at = $2, last_used_from = $3
    WHERE k.key_hash = $1 AND k.ended_at IS NULL AND k.expires_at > $2 AND k.made_by IS NOT NULL
      AND (cardinality(k.networks) = 0 OR $3::inet <<= ANY (k.networks))
    RETURNING k.id, k.name, k.manager_id, k.made_by, k.abilities, k.apps, k.expires_at";
const KEYS: &str = "SELECT k.id, k.manager_id, k.name, k.abilities, k.networks::text[] AS networks,
        k.apps, k.takes_over, coalesce(u.display_name, '') AS made_by, k.made_at, k.expires_at,
        k.last_used_at, k.ended_at, k.ended_why
    FROM app_manager_keys k LEFT JOIN users u ON u.id = k.made_by ORDER BY k.id DESC";

#[derive(Clone, Debug)]
pub struct NewKey {
    pub manager: String,
    pub name: String,
    pub abilities: BTreeSet<Ability>,
    pub networks: Vec<String>,
    pub apps: Vec<String>,
    pub takes_over: bool,
    pub days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagerView {
    pub id: String,
    pub keys: Vec<KeyView>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct KeyView {
    pub id: i64,
    pub manager_id: String,
    pub name: String,
    pub abilities: Vec<String>,
    pub networks: Vec<String>,
    pub apps: Option<Vec<String>>,
    pub takes_over: bool,
    pub made_by: String,
    pub made_at: i64,
    pub expires_at: i64,
    pub last_used_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub ended_why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Opened {
    pub id: i64,
    pub name: String,
    pub manager_id: String,
    pub made_by: i64,
    pub abilities: Vec<String>,
    pub apps: Option<Vec<String>>,
    pub expires_at: i64,
}

impl Opened {
    pub fn on(self, set: &str) -> Result<ManagerKey> {
        if !is_short_name(set) {
            return Err(Error::invalid("set", "use lowercase letters, digits and -"));
        }
        Ok(ManagerKey {
            id: self.id,
            name: self.name,
            manager: self.manager_id,
            set: set.to_owned(),
            maker: self.made_by,
        })
    }
}

pub fn require_maker(by: &By<'_>) -> Result<i64> {
    match by {
        By::Person(ctx, _) => match ctx.actor {
            Actor::Person(id) => Ok(id),
            Actor::Agent { .. } | Actor::Link(_) => Err(Error::Forbidden),
        },
        By::System(_) | By::SigningIn(_) | By::Manager(..) => Err(Error::Forbidden),
    }
}

fn checked(new: &NewKey) -> Result<&str> {
    if !is_short_name(&new.manager) {
        return Err(Error::invalid(
            "manager",
            "use 1 to 48 lowercase letters, digits and -",
        ));
    }
    let name = new.name.trim();
    if name.is_empty() || name.chars().count() > MOST_NAMES || name.chars().any(char::is_control) {
        return Err(Error::invalid("name", "use 1 to 64 characters"));
    }
    if new.abilities.is_empty() {
        return Err(Error::invalid("abilities", "choose what the key may do"));
    }
    if !(1..=LONGEST_DAYS).contains(&new.days) {
        return Err(Error::invalid("days", "a key lasts 1 to 365 days"));
    }
    let of_the_instance = [Ability::WriteSources, Ability::WritePools];
    if !new.apps.is_empty()
        && of_the_instance
            .iter()
            .any(|one| new.abilities.contains(one))
    {
        return Err(Error::invalid(
            "abilities",
            "a key for named apps changes no sources and no pools",
        ));
    }
    if new.networks.len() > MOST_NAMES || new.apps.len() > MOST_NAMES {
        return Err(Error::invalid("apps", "name at most 64"));
    }
    Ok(name)
}

pub async fn make_key(tx: &mut Tx, new: &NewKey, by: &By<'_>) -> Result<(i64, String)> {
    let maker = require_maker(by)?;
    let name = checked(new)?;
    let administrator = by.administer(tx).await?;
    let c = tx.conn().await?;
    let secret = format!("{KEY_PREFIX}{}", random_token(SECRET_LENGTH));
    let now = unix_now();
    let made = sqlx::query(MAKE_MANAGER)
        .bind(&new.manager)
        .bind(maker)
        .bind(now)
        .execute(&mut *c)
        .await?;
    if made.rows_affected() == 1 {
        let event = administrator.event("manager.create");
        append(c, &[event.about("manager", &new.manager, &new.manager)]).await?;
    }
    let named: Vec<&str> = new.abilities.iter().map(|one| one.as_str()).collect();
    let id: i64 = sqlx::query_scalar(MAKE_KEY)
        .bind(&new.manager)
        .bind(name)
        .bind(digest(&secret).as_slice())
        .bind(&named)
        .bind(&new.networks)
        .bind(Some(&new.apps).filter(|apps| !apps.is_empty()))
        .bind(maker)
        .bind(now)
        .bind(now + new.days * SECONDS_PER_DAY)
        .bind(new.takes_over)
        .fetch_one(&mut *c)
        .await
        .map_err(unreadable_network)?;
    let details = [
        ("id", id.to_string()),
        ("name", name.to_owned()),
        ("abilities", named.join(", ")),
        ("networks", new.networks.join(", ")),
        ("apps", new.apps.join(", ")),
        ("takes_over", new.takes_over.to_string()),
        ("days", new.days.to_string()),
    ];
    let details = details.map(|(field, value)| (field.to_owned(), value));
    let event = administrator
        .event("manager.key.create")
        .about("manager", &new.manager, &new.manager)
        .with(details.into());
    append(c, &[event]).await?;
    Ok((id, secret))
}

fn unreadable_network(error: sqlx::Error) -> Error {
    let code = error.as_database_error().and_then(|failure| failure.code());
    if code.as_deref() == Some("22P02") {
        return Error::invalid("networks", "write a network as 192.0.2.0/24");
    }
    error.into()
}

pub async fn end_key(tx: &mut Tx, id: i64, why: &str, by: &By<'_>) -> Result<()> {
    require_maker(by)?;
    let why = why.trim();
    if why.is_empty() || why.chars().count() > LONGEST_REASON {
        return Err(Error::invalid("reason", "say why, in 1 to 300 characters"));
    }
    let administrator = by.administer(tx).await?;
    let c = tx.conn().await?;
    let ended: Option<(String, String)> = sqlx::query_as(END_KEY)
        .bind(id)
        .bind(unix_now())
        .fetch_optional(&mut *c)
        .await?;
    let (manager, name) = ended.ok_or(Error::NotFound)?;
    let details = [
        ("id".to_owned(), id.to_string()),
        ("name".to_owned(), name),
        ("reason".to_owned(), why.to_owned()),
    ];
    let event = administrator
        .event("manager.key.revoke")
        .about("manager", &manager, &manager)
        .with(details.into());
    append(c, &[event]).await
}

pub async fn end_keys_of_a_backup(c: &mut PgConnection) -> Result<()> {
    sqlx::query(END_ALL).bind(unix_now()).execute(c).await?;
    Ok(())
}

pub async fn open_key(tx: &mut Tx, secret: &str, address: &str) -> Result<Opened> {
    if !secret.starts_with(KEY_PREFIX) {
        return Err(Error::Unauthorized);
    }
    sqlx::query_as(OPEN)
        .bind(digest(secret).as_slice())
        .bind(unix_now())
        .bind(address)
        .fetch_optional(tx.conn().await?)
        .await?
        .ok_or(Error::Unauthorized)
}

pub async fn managers(c: &mut PgConnection) -> Result<Vec<ManagerView>> {
    let mut keys: Vec<KeyView> = sqlx::query_as(KEYS).fetch_all(&mut *c).await?;
    for key in &keys {
        abilities(&key.abilities)?;
    }
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM app_managers ORDER BY id")
        .fetch_all(c)
        .await?;
    Ok(ids
        .into_iter()
        .map(|id| {
            let (own, others) = keys.drain(..).partition(|key| key.manager_id == id);
            keys = others;
            ManagerView { id, keys: own }
        })
        .collect())
}

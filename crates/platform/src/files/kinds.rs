use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::files::kinds_feed::relist;
use crate::files::kinds_walk::Feed;
use crate::files::kinds_watch::emit;
use crate::files::{FileGifts, Giving, node_of};
use acloud_base::Ctx;
use acloud_base::secret::unix_now;
use acloud_people::agents::leave_app;
use acloud_people::{By, Client};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult, audit,
};

const DECLARED: &str = "SELECT kinds_declared_by($1)";
const PERMITTED: &str = "SELECT kinds_permitted_to($1)";
const WHY: &str = "SELECT coalesce(section.value -> 'why' ->> $2, section.value -> 'why' ->> 'en')
    FROM plugin_component_live_members m
    CROSS JOIN LATERAL jsonb_array_elements(
        coalesce(m.manifest_json -> 'reads_all', '[]'::jsonb)) AS section(value)
    WHERE m.plugin_id = $1 LIMIT 1";
const GRANT: &str = "SELECT g.kinds, g.with_shared, g.given_at FROM plugin_kind_grants g
    JOIN users u ON u.id = g.person_id AND NOT u.is_disabled
    WHERE g.tenant = $1 AND g.plugin_id = $2 AND g.person_id = $3";
const GIVE: &str = "INSERT INTO plugin_kind_grants
    (tenant, plugin_id, person_id, kinds, with_shared, given_at, compare_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7)
    ON CONFLICT (tenant, plugin_id, person_id) DO UPDATE SET
        kinds = excluded.kinds, with_shared = excluded.with_shared,
        given_at = excluded.given_at, refused_at = NULL, look_at = 0,
        compare_at = 0, failures = 0, retry_at = 0";
const REFUSE: &str = "INSERT INTO plugin_kind_grants
    (tenant, plugin_id, person_id, kinds, refused_at)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT (tenant, plugin_id, person_id) DO UPDATE SET
        kinds = excluded.kinds, refused_at = excluded.refused_at
    WHERE plugin_kind_grants.given_at IS NULL";
const TAKE_BACK: &str = "DELETE FROM plugin_kind_grants
    WHERE tenant = $1 AND plugin_id = $2 AND person_id = $3 AND given_at IS NOT NULL";
const GIVEN_BY: &str = "SELECT plugin_id, kinds, with_shared, given_at FROM plugin_kind_grants
    WHERE tenant = $1 AND person_id = $2 AND given_at IS NOT NULL AND kinds <> '{}'
    ORDER BY plugin_id";
const SWITCH: &str = "SELECT kinds_declared_by($1), kinds_permitted_to($1),
    (SELECT count(DISTINCT person_id) FROM plugin_kind_grants
    WHERE plugin_id = $1 AND given_at IS NOT NULL AND kinds <> '{}')";
const DROP_OF_APP: &str = "DELETE FROM plugin_kind_grants WHERE plugin_id = $1
    RETURNING tenant, person_id, given_at IS NOT NULL";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingState {
    NotAsked,
    Refused,
    Given,
    SwitchedOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub state: ReadingState,
    pub kinds: Vec<String>,
    pub asks: Vec<String>,
    pub with_shared: bool,
    pub since: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct GivenReading {
    pub plugin_id: String,
    pub kinds: Vec<String>,
    pub with_shared: bool,
    pub given_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingSwitch {
    pub asks: Vec<String>,
    pub is_allowed: bool,
    pub people: i64,
}

#[derive(sqlx::FromRow)]
struct Held {
    kinds: Vec<String>,
    with_shared: bool,
    given_at: Option<i64>,
}

fn sorted(mut kinds: Vec<String>) -> Vec<String> {
    kinds.sort();
    kinds.dedup();
    kinds
}

pub(super) fn person_of(by: &Invocation, named: Option<&str>) -> CapabilityResult<i64> {
    if by.agent_key.is_some() {
        return Err(CapabilityError::Denied);
    }
    holder_of(by, named)
}

pub(super) fn holder_of(by: &Invocation, named: Option<&str>) -> CapabilityResult<i64> {
    let named = named.map(node_of).transpose()?;
    match (&by.principal, named) {
        (Principal::User(acting), None) => Ok(*acting),
        (Principal::User(acting), Some(named)) if named == *acting => Ok(named),
        (Principal::User(_), Some(_)) => Err(CapabilityError::Denied),
        (Principal::Service(_), Some(named)) if by.is_unattended => Ok(named),
        (Principal::Service(_), Some(_)) => Err(CapabilityError::Denied),
        (Principal::Service(_), None) => Err(CapabilityError::Invalid("name the person".into())),
    }
}

pub(super) const COMPARE_EVERY: i64 = 24 * 3600 * 1_000_000;

pub(super) fn now_micros() -> i64 {
    unix_now().saturating_mul(1_000_000)
}

async fn kinds_of(
    c: &mut PgConnection,
    query: &'static str,
    plugin: &str,
) -> CapabilityResult<Vec<String>> {
    let found = sqlx::query_scalar(query).bind(plugin).fetch_one(c).await?;
    Ok(sorted(found))
}

pub(super) async fn reading(
    c: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    person: i64,
) -> CapabilityResult<Reading> {
    let declared = kinds_of(c, DECLARED, plugin).await?;
    if declared.is_empty() {
        return Err(CapabilityError::NotFound);
    }
    let asks = kinds_of(c, PERMITTED, plugin).await?;
    let is_off = asks.is_empty();
    let held: Option<Held> = sqlx::query_as(GRANT)
        .bind(tenant)
        .bind(plugin)
        .bind(person)
        .fetch_optional(&mut *c)
        .await?;
    let mut reading = Reading {
        state: ReadingState::NotAsked,
        kinds: Vec::new(),
        asks,
        with_shared: false,
        since: None,
    };
    match held {
        _ if is_off => reading.state = ReadingState::SwitchedOff,
        Some(held) if held.given_at.is_some() && !held.kinds.is_empty() => {
            reading.state = ReadingState::Given;
            reading.kinds = sorted(held.kinds);
            reading.kinds.retain(|kind| reading.asks.contains(kind));
            reading.with_shared = held.with_shared;
            reading.since = held.given_at;
        }
        Some(held) if held.given_at.is_none() => reading.state = ReadingState::Refused,
        Some(_) => {}
        None => {}
    }
    Ok(reading)
}

impl FileGifts {
    pub async fn reading_of(&self, by: Giving<'_>) -> CapabilityResult<Reading> {
        let mut c = self.access.db.acquire().await?;
        reading(&mut c, (by.tenant, by.plugin), by.person).await
    }

    pub async fn reading_why(
        &self,
        plugin: &str,
        language: &str,
    ) -> CapabilityResult<Option<String>> {
        let found: Option<Option<String>> = sqlx::query_scalar(WHY)
            .bind(plugin)
            .bind(language)
            .fetch_optional(&self.access.db)
            .await?;
        Ok(found.flatten())
    }

    pub async fn allow_reading(
        &self,
        by: Giving<'_>,
        client: &Client,
        kinds: Vec<String>,
        with_shared: bool,
    ) -> CapabilityResult<u64> {
        let mut tx = self.access.db.begin().await?;
        let now = reading(&mut tx, (by.tenant, by.plugin), by.person).await?;
        if now.state == ReadingState::SwitchedOff {
            return Err(CapabilityError::Denied);
        }
        let kinds = sorted(kinds);
        if kinds != now.asks {
            return Err(CapabilityError::Conflict(
                "the app asks for something else".into(),
            ));
        }
        sqlx::query(GIVE)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.person)
            .bind(&kinds)
            .bind(with_shared)
            .bind(unix_now())
            .bind(now_micros().saturating_add(COMPARE_EVERY))
            .execute(&mut *tx)
            .await?;
        let feed = Feed {
            tenant: by.tenant,
            plugin: by.plugin,
            person: by.person,
        };
        relist(&mut tx, feed).await?;
        let what = json!({ "kinds": kinds, "with_shared": with_shared });
        let action = "component.reading.give";
        self.note(&mut tx, (by, client), action, what).await?;
        let left = leave_app(&mut tx, by.person, by.plugin).await?;
        if left > 0 {
            let what = json!({ "keys": left });
            let action = "component.reading.leave_agents";
            self.note(&mut tx, (by, client), action, what).await?;
        }
        tx.commit().await?;
        Ok(left)
    }

    pub async fn refuse_reading(&self, by: Giving<'_>, client: &Client) -> CapabilityResult<()> {
        let mut tx = self.access.db.begin().await?;
        let now = reading(&mut tx, (by.tenant, by.plugin), by.person).await?;
        sqlx::query(REFUSE)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.person)
            .bind(&now.asks)
            .bind(unix_now())
            .execute(&mut *tx)
            .await?;
        let what = json!({ "kinds": now.asks });
        let action = "component.reading.refuse";
        self.note(&mut tx, (by, client), action, what).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn take_reading_back(&self, by: Giving<'_>, client: &Client) -> CapabilityResult<()> {
        let mut tx = self.access.db.begin().await?;
        let removed = sqlx::query(TAKE_BACK)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.person)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if removed == 0 {
            return Err(CapabilityError::NotFound);
        }
        let whose = (by.tenant, by.plugin, by.person);
        emit(&mut tx, whose, "reading.ended", now_micros()).await?;
        let action = "component.reading.take_back";
        self.note(&mut tx, (by, client), action, json!({})).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn readings_given_by(
        &self,
        tenant: &str,
        person: i64,
    ) -> CapabilityResult<Vec<GivenReading>> {
        Ok(sqlx::query_as(GIVEN_BY)
            .bind(tenant)
            .bind(person)
            .fetch_all(&self.access.db)
            .await?)
    }

    pub async fn reading_switch(&self, plugin: &str) -> CapabilityResult<ReadingSwitch> {
        let (asks, permitted, people): (Vec<String>, Vec<String>, i64) = sqlx::query_as(SWITCH)
            .bind(plugin)
            .fetch_one(&self.access.db)
            .await?;
        Ok(ReadingSwitch {
            is_allowed: !permitted.is_empty(),
            asks,
            people,
        })
    }

    async fn note(
        &self,
        tx: &mut PgConnection,
        (by, client): (Giving<'_>, &Client),
        action: &str,
        details: Value,
    ) -> CapabilityResult<()> {
        let person = Ctx::person(by.person, &self.access.iam);
        let from = By::Person(person, client.clone());
        audit::record_from(tx, &from, action, by.plugin, details).await?;
        Ok(())
    }
}

pub async fn drop_readings(c: &mut PgConnection, plugin: &str) -> CapabilityResult<()> {
    let dropped: Vec<(String, i64, bool)> = sqlx::query_as(DROP_OF_APP)
        .bind(plugin)
        .fetch_all(&mut *c)
        .await?;
    for (tenant, person, was_given) in dropped {
        if was_given {
            emit(c, (&tenant, plugin, person), "reading.ended", now_micros()).await?;
        }
    }
    Ok(())
}

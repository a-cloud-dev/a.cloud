use std::collections::HashSet;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

use super::authorization::Audience;
use super::notices::{app_path, check_subjects, subjects};
use super::work::{Delivery, Effect, check_id};
use super::{Capabilities, CapabilityError, CapabilityResult};
use crate::iam::plugin::{PluginLens, PluginRules};
use crate::search::store::{PluginDoc, store_plugin_doc};

const DUE: &str = "SELECT id, tenant, plugin_id, job_key, payload FROM plugin_work
    WHERE scope = $1 AND kind = 'search' ORDER BY id LIMIT 100 FOR UPDATE SKIP LOCKED";
const DONE: &str = "DELETE FROM plugin_work WHERE id = $1";
const UPSERT: &str = "INSERT INTO plugin_search_entries (tenant, plugin_id, entry_id, about)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (tenant, plugin_id, entry_id) DO UPDATE SET about = excluded.about
    RETURNING id";
const FORGET: &str = "DELETE FROM search_doc WHERE kind = 9 AND ref_id IN (
        SELECT id FROM plugin_search_entries
        WHERE tenant = $1 AND plugin_id = $2 AND entry_id = $3)";
const FORGET_ENTRY: &str = "DELETE FROM plugin_search_entries
    WHERE tenant = $1 AND plugin_id = $2 AND entry_id = $3";
const ENTRIES: &str = "SELECT e.id, e.tenant, e.plugin_id, e.about FROM plugin_search_entries e
    WHERE e.id = ANY($1) AND EXISTS (SELECT 1 FROM plugin_component_live_members m
        JOIN plugin_component_scopes s
            ON s.scope = m.scope AND s.active_generation = m.generation
        WHERE m.plugin_id = e.plugin_id)";
const PERSON: &str = "SELECT is_admin,
    coalesce((SELECT value FROM settings WHERE key = $2), '') FROM users WHERE id = $1";
const REINDEX: &str = "SELECT acloud_plugin_host.put(m.plugin_id, $2, m.scope,
        jsonb_build_array(jsonb_build_object('kind', 'source', 'name', 'source', 'key', '',
            'payload', '{}'::jsonb)))
    FROM plugin_component_scopes s
    JOIN plugin_component_live_members m ON m.scope = s.scope AND m.generation = s.active_generation
    JOIN plugin_component_exports e ON e.plugin_id = m.plugin_id AND e.digest = m.digest
    WHERE s.scope = $1 AND e.interface_id LIKE 'acloud:platform/search-source@%'";

const READABLE: &str = include_str!("../../sql/plugins/readable_entries.sql");

const MAX_TITLE: usize = 300;
const MAX_TEXT: usize = 64 * 1024;
const MICROS: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEntry {
    pub id: String,
    pub about: Vec<(String, String)>,
    pub title: String,
    pub text: String,
    pub path: String,
    pub changed_at: i64,
}

#[derive(sqlx::FromRow)]
struct Due {
    id: i64,
    tenant: String,
    plugin_id: String,
    job_key: String,
    payload: Value,
}

pub(super) fn entry_effect(plugin: &str, entry: &SearchEntry) -> CapabilityResult<Effect> {
    check_id(&entry.id)?;
    check_subjects(&entry.about)?;
    let path = app_path(plugin, &entry.path)?;
    if entry.title.len() > MAX_TITLE || entry.text.len() > MAX_TEXT {
        return Err(CapabilityError::Limit(
            "a title is 300 bytes and a text 64 KiB at most".into(),
        ));
    }
    let payload = json!({
        "about": subjects(&entry.about), "title": entry.title, "text": entry.text,
        "path": path, "changed_at": entry.changed_at.div_euclid(MICROS),
    });
    Ok(Effect::new(
        "search",
        "entry",
        Some(entry.id.clone()),
        payload,
    ))
}

pub(super) fn removal_effect(id: &str) -> CapabilityResult<Effect> {
    check_id(id)?;
    let payload = json!({ "removed": true });
    Ok(Effect::new("search", "entry", Some(id.to_owned()), payload))
}

fn subject_pairs(about: &Value) -> Vec<(String, String)> {
    about
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| {
            let kind = one["kind"].as_str()?.to_owned();
            Some((kind, one["id"].as_str()?.to_owned()))
        })
        .collect()
}

pub(crate) async fn visible_entries(
    db: &PgPool,
    user: i64,
    ids: &[i64],
) -> crate::Result<HashSet<i64>> {
    let rows: Vec<(i64, String, String, Value)> =
        sqlx::query_as(ENTRIES).bind(ids).fetch_all(db).await?;
    let Some(hidden) = hidden_apps(db, user).await? else {
        return Ok(HashSet::new());
    };
    let rules = PluginRules::load(db).await?;
    let mut visible = HashSet::new();
    for (id, tenant, plugin, about) in &rows {
        if hidden.contains(plugin) {
            continue;
        }
        let audience = Audience { tenant, plugin };
        let seeing = audience
            .who_sees(db, &rules, &subject_pairs(about), &[user])
            .await?;
        if seeing.contains(&user) {
            visible.insert(*id);
        }
    }
    Ok(visible)
}

async fn hidden_apps(db: &PgPool, user: i64) -> crate::Result<Option<Vec<String>>> {
    let person: Option<(bool, String)> = sqlx::query_as(PERSON)
        .bind(user)
        .bind(crate::instance::APPS_OFF)
        .fetch_optional(db)
        .await?;
    Ok(person.map(|(is_admin, apps_off)| {
        if is_admin {
            Vec::new()
        } else {
            crate::instance::switched_off(&apps_off)
        }
    }))
}

pub(crate) async fn readable_entries(db: &PgPool, user: i64) -> crate::Result<Vec<i64>> {
    let Some(hidden) = hidden_apps(db, user).await? else {
        return Ok(Vec::new());
    };
    let opened = PluginLens::load(db, user).await?.opened();
    Ok(sqlx::query_scalar(READABLE)
        .bind(user)
        .bind(opened.plugins)
        .bind(opened.numbers)
        .bind(hidden)
        .fetch_all(db)
        .await?)
}

async fn forget(tx: &mut PgConnection, due: &Due) -> CapabilityResult<()> {
    for statement in [FORGET, FORGET_ENTRY] {
        sqlx::query(statement)
            .bind(&due.tenant)
            .bind(&due.plugin_id)
            .bind(&due.job_key)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

async fn index_one(tx: &mut PgConnection, due: &Due) -> CapabilityResult<()> {
    if due.payload["removed"] == true {
        return forget(tx, due).await;
    }
    let number: i64 = sqlx::query_scalar(UPSERT)
        .bind(&due.tenant)
        .bind(&due.plugin_id)
        .bind(&due.job_key)
        .bind(&due.payload["about"])
        .fetch_one(&mut *tx)
        .await?;
    let field = |name: &str| due.payload[name].as_str().unwrap_or_default();
    let doc = PluginDoc {
        number,
        title: field("title"),
        path: field("path"),
        body: field("text"),
        modified_at: due.payload["changed_at"].as_i64().unwrap_or_default(),
    };
    store_plugin_doc(tx, doc)
        .await
        .map_err(|_| CapabilityError::Unavailable)
}

impl Capabilities {
    pub async fn request_reindex(&self, scope: &str, tenant: &str) -> CapabilityResult<()> {
        sqlx::query(REINDEX)
            .bind(scope)
            .bind(tenant)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub(super) async fn index_waiting(&self, scope: &str) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        let due: Vec<Due> = sqlx::query_as(DUE).bind(scope).fetch_all(&mut *tx).await?;
        for one in &due {
            index_one(&mut tx, one).await?;
            sqlx::query(DONE).bind(one.id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn index_page(
        &self,
        delivery: &Delivery,
        entries: &[SearchEntry],
        next: Option<&str>,
    ) -> CapabilityResult<()> {
        let mut effects = entries
            .iter()
            .map(|entry| entry_effect(&delivery.plugin, entry))
            .collect::<CapabilityResult<Vec<_>>>()?;
        if let Some(after) = next {
            let payload = json!({ "after": after });
            effects.push(Effect::new(
                "source",
                "source",
                Some(String::new()),
                payload,
            ));
        }
        self.put(
            &delivery.plugin,
            &delivery.tenant,
            &delivery.scope,
            &effects,
        )
        .await
    }
}

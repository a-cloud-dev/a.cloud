use std::collections::HashSet;

use acloud_base::{Db, Tx};
use acloud_search::{Body, Doc, Kind, Ref, document, put};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

use super::authorization::{Audience, Declarations};
use super::notices::{app_path, check_subjects, subjects};
use super::work::{Delivery, Effect, WorkQueue, check_id};
use super::{CapabilityError, CapabilityResult};
use crate::iam::plugin::{PluginLens, PluginRules};

const DUE: &str = "SELECT id, tenant, plugin_id, job_key, payload FROM plugin_work
    WHERE scope = $1 AND kind = 'search'
      AND EXISTS (SELECT 1 FROM plugins p WHERE p.id = plugin_work.plugin_id)
    ORDER BY id LIMIT 100 FOR UPDATE SKIP LOCKED";
const DONE: &str = "DELETE FROM plugin_work WHERE id = $1";
const UPSERT: &str = "INSERT INTO plugin_search_entries (tenant, plugin_id, entry_id, about)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (tenant, plugin_id, entry_id) DO UPDATE SET about = excluded.about
    RETURNING id";
const FORGET: &str = "DELETE FROM plugin_search_entries
    WHERE tenant = $1 AND plugin_id = $2 AND entry_id = $3 RETURNING id";
const ENTRIES: &str = "SELECT e.id, e.tenant, e.plugin_id, e.about FROM plugin_search_entries e
    WHERE e.id = ANY($1) AND EXISTS (SELECT 1 FROM plugin_component_live_members m
        JOIN plugin_component_scopes s
            ON s.scope = m.scope AND s.active_generation = m.generation
        WHERE m.plugin_id = e.plugin_id)";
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
pub(super) const MICROS: i64 = 1_000_000;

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

pub(super) fn subject_pairs(about: &Value) -> Vec<(String, String)> {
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

const fn entry_ref(id: i64) -> Ref {
    Ref {
        kind: Kind::Plugin,
        id,
    }
}

pub(super) async fn forget_entries(tx: &mut Tx, numbers: &[i64]) -> crate::Result<()> {
    let refs: Vec<Ref> = numbers.iter().copied().map(entry_ref).collect();
    acloud_search::forget(tx, &refs).await
}

pub(crate) async fn visible_entries(
    connection: &mut PgConnection,
    user: i64,
    ids: &[i64],
) -> crate::Result<HashSet<i64>> {
    let rows: Vec<(i64, String, String, Value)> = sqlx::query_as(ENTRIES)
        .bind(ids)
        .fetch_all(&mut *connection)
        .await?;
    let rules = PluginRules::load(&mut *connection).await?;
    let mut declarations = Declarations::default();
    let mut visible = HashSet::new();
    for (id, tenant, plugin, about) in &rows {
        let audience = Audience {
            tenant,
            plugin,
            digest: None,
        };
        let seeing = audience
            .who_sees(
                &mut *connection,
                &rules,
                &mut declarations,
                &subject_pairs(about),
                &[user],
            )
            .await?;
        if seeing.contains(&user) {
            visible.insert(*id);
        }
    }
    Ok(visible)
}

pub(crate) async fn readable_entries(
    connection: &mut PgConnection,
    user: i64,
) -> crate::Result<Vec<i64>> {
    readable_of(connection, user, None).await
}

pub(super) async fn readable_of(
    connection: &mut PgConnection,
    user: i64,
    app: Option<(&str, &str)>,
) -> crate::Result<Vec<i64>> {
    let opened = PluginLens::load(&mut *connection, user).await?.opened();
    Ok(sqlx::query_scalar(READABLE)
        .bind(user)
        .bind(opened.plugins)
        .bind(opened.numbers)
        .bind(app.map(|(tenant, _)| tenant))
        .bind(app.map(|(_, plugin)| plugin))
        .fetch_all(connection)
        .await?)
}

async fn index_one(tx: &mut Tx, due: &Due) -> CapabilityResult<()> {
    if due.payload["removed"] == true {
        let numbers: Vec<i64> = sqlx::query_scalar(FORGET)
            .bind(&due.tenant)
            .bind(&due.plugin_id)
            .bind(&due.job_key)
            .fetch_all(tx.conn().await?)
            .await?;
        return Ok(forget_entries(tx, &numbers).await?);
    }
    let number: i64 = sqlx::query_scalar(UPSERT)
        .bind(&due.tenant)
        .bind(&due.plugin_id)
        .bind(&due.job_key)
        .bind(&due.payload["about"])
        .fetch_one(tx.conn().await?)
        .await?;
    let field = |name: &str| due.payload[name].as_str().unwrap_or_default().to_owned();
    let of = entry_ref(number);
    let doc = Doc {
        of,
        title: field("title"),
        path: field("path"),
        author: None,
        modified_at: due.payload["changed_at"].as_i64().unwrap_or_default(),
        places: vec![document(of)],
        body: Body::Given(field("text")),
    };
    put(tx, &[doc])
        .await
        .map_err(|_| CapabilityError::Unavailable)
}

#[derive(Clone)]
pub struct SearchIndex {
    pub(super) db: PgPool,
    work: WorkQueue,
}

impl SearchIndex {
    pub fn new(db: PgPool) -> Self {
        Self {
            work: WorkQueue::new(db.clone()),
            db,
        }
    }

    pub async fn ask_again(&self, scope: &str, tenant: &str) -> CapabilityResult<()> {
        sqlx::query(REINDEX)
            .bind(scope)
            .bind(tenant)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn take_in(&self, scope: &str) -> CapabilityResult<()> {
        let mut tx = Db::new(self.db.clone()).begin();
        let due: Vec<Due> = sqlx::query_as(DUE)
            .bind(scope)
            .fetch_all(tx.conn().await?)
            .await?;
        for one in &due {
            index_one(&mut tx, one).await?;
            sqlx::query(DONE)
                .bind(one.id)
                .execute(tx.conn().await?)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn page(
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
        self.work
            .put(
                &delivery.plugin,
                &delivery.tenant,
                &delivery.scope,
                &effects,
            )
            .await
    }
}

use std::collections::BTreeSet;

use acloud_base::Tx;
use acloud_people::managers::Ability;
use acloud_people::{Administrator, By};
use acloud_rights::audit::record_by;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;

use super::door::{lock, overrule};
use super::error::ComponentError;
use super::model::PluginRegistry;
use super::registries::add;
use super::registry_token::{forget, is_same_place};
use super::trust::{Trust, trust};

const ADDRESS: &str = "SELECT url FROM plugin_registries WHERE id = $1 FOR UPDATE";
const TRUSTED_AT: &str = "SELECT a.id, a.generation FROM plugin_component_authorities a
    JOIN plugin_registries r ON lower(trim(r.public_key_ed25519)) = a.id
    WHERE r.id = $1 AND a.trusted";
const DISTRUST: &str = "UPDATE plugin_component_authorities t
    SET trusted = false, generation = t.generation + 1
    WHERE t.id = $1 AND t.trusted AND t.generation = $2 AND NOT EXISTS (
        SELECT 1 FROM plugin_component_scopes s
        JOIN plugin_component_members m
          ON (m.scope, m.generation) = (s.scope, s.active_generation)
        JOIN plugin_component_artifacts a ON (a.plugin_id, a.digest) = (m.plugin_id, m.digest)
        WHERE a.authority = t.id AND m.authority_epoch = t.generation)";
const REMOVE: &str = "DELETE FROM plugin_registries r
    WHERE r.id = $1 AND r.url = $2 AND NOT EXISTS (
        SELECT 1 FROM plugins p
        JOIN plugin_component_scopes s ON true
        JOIN plugin_component_members m
          ON (m.scope, m.generation, m.plugin_id) = (s.scope, s.active_generation, p.id)
        WHERE p.source_registry_id = r.id)";
const MOVE_BACK: &str = "UPDATE plugin_registries
    SET url = $3, index_etag = '', cached_index_json = '{}', synced_at = NULL, sync_error = '',
        silence_told_at = NULL, placed_at = extract(epoch FROM now())::bigint
    WHERE id = $1 AND url = $2";

#[derive(Debug, Serialize, Deserialize)]
struct Source {
    id: String,
    url: String,
    before: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Trusted {
    source: String,
    authority: String,
    generation: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[must_use = "a change that fails later takes back what it brought"]
pub struct Brought {
    sources: Vec<Source>,
    trusted: Vec<Trusted>,
}

impl Brought {
    pub const fn is_empty(&self) -> bool {
        self.sources.is_empty() && self.trusted.is_empty()
    }

    pub fn names(&self) -> Vec<String> {
        let sources = self.sources.iter().map(|one| &one.id);
        let all = sources.chain(self.trusted.iter().map(|one| &one.source));
        let all: BTreeSet<&String> = all.collect();
        all.into_iter().cloned().collect()
    }
}

async fn hold_sources(
    c: &mut PgConnection,
    sources: &[PluginRegistry],
    by: &By<'_>,
) -> Result<(), ComponentError> {
    if sources.is_empty() {
        return Ok(());
    }
    by.managing(c, Ability::WriteSources).await?;
    lock(c).await
}

pub async fn bring_in(
    tx: &mut Tx,
    (sources, trusted): (&[PluginRegistry], &[String]),
    by: &By<'_>,
) -> Result<Brought, ComponentError> {
    let mut brought = Brought::default();
    hold_sources(tx.conn().await?, sources, by).await?;
    for source in sources {
        let before: Option<String> = sqlx::query_scalar(ADDRESS)
            .bind(&source.id)
            .fetch_optional(tx.conn().await?)
            .await?;
        let kept = add(tx, source, by).await?;
        brought.sources.push(Source {
            id: kept.id,
            url: kept.url,
            before,
        });
    }
    for source in trusted {
        let earlier = trusted_at(tx.conn().await?, source).await?;
        trust(tx, Trust::Registry(source), true, by).await?;
        if earlier.is_some() {
            continue;
        }
        let now = trusted_at(tx.conn().await?, source).await?;
        if let Some((authority, generation)) = now {
            brought.trusted.push(Trusted {
                source: source.clone(),
                authority,
                generation,
            });
        }
    }
    Ok(brought)
}

async fn trusted_at(
    c: &mut PgConnection,
    source: &str,
) -> acloud_base::Result<Option<(String, i64)>> {
    Ok(sqlx::query_as(TRUSTED_AT)
        .bind(source)
        .fetch_optional(c)
        .await?)
}

pub(super) async fn take_back(
    tx: &mut Tx,
    brought: &Brought,
    by: &By<'_>,
) -> Result<Vec<String>, ComponentError> {
    let mut stays = BTreeSet::new();
    let c = tx.conn().await?;
    let by = overrule(c, by).await?.by;
    for one in &brought.trusted {
        let done = sqlx::query(DISTRUST)
            .bind(&one.authority)
            .bind(one.generation)
            .execute(&mut *c)
            .await?;
        if done.rows_affected() > 0 {
            record_by(c, by, "component.distrust", &one.authority, json!({})).await?;
        } else if trusted_at(c, &one.source).await?.is_some() {
            stays.insert(one.source.clone());
        }
    }
    for source in &brought.sources {
        if !source_back(c, source, by).await? {
            stays.insert(source.id.clone());
        }
    }
    Ok(stays.into_iter().collect())
}

async fn source_back(
    c: &mut PgConnection,
    source: &Source,
    by: Administrator<'_>,
) -> Result<bool, ComponentError> {
    let statement = match &source.before {
        None => sqlx::query(REMOVE).bind(&source.id).bind(&source.url),
        Some(before) if *before == source.url => return Ok(true),
        Some(before) => sqlx::query(MOVE_BACK)
            .bind(&source.id)
            .bind(&source.url)
            .bind(before),
    };
    if statement.execute(&mut *c).await?.rows_affected() > 0 {
        record_by(c, by, "registry.take_back", &source.id, json!({})).await?;
        let before = source.before.as_deref();
        if before.is_some_and(|before| !is_same_place(before, &source.url)) {
            forget(c, &source.id, by).await?;
        }
        return Ok(true);
    }
    let address: Option<String> = sqlx::query_scalar(ADDRESS)
        .bind(&source.id)
        .fetch_optional(c)
        .await?;
    Ok(address.as_ref() != Some(&source.url))
}

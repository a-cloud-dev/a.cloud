use std::collections::BTreeMap;

use acloud_base::Tx;
use acloud_base::audit::append;
use acloud_people::{Administrator, By};
use serde_json::Value;
use sqlx::PgConnection;

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

use super::DEFAULT_COMPONENT_SCOPE;
use super::authors::{self, KeyChange};
use super::door::{Named, enter_source, read_source};
use super::error::ComponentError;
use super::generations::lock_scope;
use super::index_age::judge;
use super::model::{PluginRegistry, is_registry_key};
use super::registry_token::{forget, is_same_place};
use super::withdrawals::{Withdrawal, take_over};

const MOVE: &str = "UPDATE plugin_registries r
    SET url = $2, index_etag = '', cached_index_json = '{}', synced_at = NULL, sync_error = '',
        silence_told_at = NULL, placed_at = extract(epoch FROM now())::bigint
    FROM (SELECT id, url FROM plugin_registries WHERE id = $1 FOR UPDATE) before
    WHERE r.id = before.id AND r.public_key_ed25519 = $3 AND r.url <> $2
    RETURNING r.id, r.name, r.url, r.public_key_ed25519, r.enabled, r.index_etag AS etag,
              r.cached_index_json, r.synced_at, r.sync_error, before.url AS moved_from";

#[derive(sqlx::FromRow)]
struct Moved {
    moved_from: String,
    #[sqlx(flatten)]
    source: PluginRegistry,
}

pub async fn add(
    tx: &mut Tx,
    registry: &PluginRegistry,
    by: &By<'_>,
) -> std::result::Result<PluginRegistry, ComponentError> {
    require_key(&registry.public_key_ed25519)?;
    let c = tx.conn().await?;
    let named = Named {
        source: &registry.id,
        key: &registry.public_key_ed25519,
    };
    let entered = enter_source(c, named, by).await?;
    let row = sqlx::query_as::<_, PluginRegistry>(
        "INSERT INTO plugin_registries \
         (id, name, url, public_key_ed25519, enabled, index_etag, cached_index_json, synced_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT (id) DO NOTHING \
         RETURNING id, name, url, public_key_ed25519, enabled, index_etag AS etag, \
                   cached_index_json, synced_at, sync_error",
    )
    .bind(&registry.id)
    .bind(&registry.name)
    .bind(&registry.url)
    .bind(&registry.public_key_ed25519)
    .bind(registry.enabled)
    .bind(&registry.etag)
    .bind(&registry.cached_index_json)
    .bind(registry.synced_at)
    .fetch_optional(&mut *c)
    .await?;
    let source = match row {
        Some(added) => added,
        None => relocate(c, registry, entered.by).await?,
    };
    entered.hold_source(c, &source.id).await?;
    Ok(source)
}

async fn relocate(
    c: &mut PgConnection,
    wanted: &PluginRegistry,
    by: Administrator<'_>,
) -> Result<PluginRegistry> {
    let moved: Option<Moved> = sqlx::query_as(MOVE)
        .bind(&wanted.id)
        .bind(&wanted.url)
        .bind(&wanted.public_key_ed25519)
        .fetch_optional(&mut *c)
        .await?;
    let Moved { moved_from, source } =
        moved.ok_or_else(|| Error::AlreadyExists(wanted.name.clone()))?;
    let event = by
        .event("admin.registry.move")
        .about("registry", &source.id, &source.name)
        .with(BTreeMap::from([
            ("from".to_owned(), without_secrets(&moved_from)),
            ("to".to_owned(), without_secrets(&source.url)),
        ]));
    append(c, &[event]).await?;
    if !is_same_place(&moved_from, &source.url) {
        forget(c, &source.id, by).await?;
    }
    Ok(source)
}

pub fn without_secrets(address: &str) -> String {
    let place = address.split(['?', '#']).next().unwrap_or_default();
    let (scheme, rest) = place.split_once("://").unwrap_or(("", place));
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if place == address && !authority.contains('@') {
        return address.to_owned();
    }
    let host = authority.rsplit('@').next().unwrap_or_default();
    format!("{scheme}://{host}/{path}")
}

pub async fn record_sync(
    tx: &mut Tx,
    source: &PluginRegistry,
    error: &str,
    by: &By<'_>,
) -> Result<()> {
    let c = tx.conn().await?;
    read_source(c, by).await?;
    sqlx::query("UPDATE plugin_registries SET sync_error = $3 WHERE id = $1 AND url = $2")
        .bind(&source.id)
        .bind(&source.url)
        .bind(error)
        .execute(&mut *c)
        .await?;
    Ok(())
}

pub struct ReadIndex<'a> {
    pub etag: &'a str,
    pub content: &'a Value,
    pub made_at: Option<i64>,
    pub withdrawn: &'a [Withdrawal],
    pub key_changes: &'a [KeyChange],
}

#[derive(sqlx::FromRow)]
struct Kept {
    public_key_ed25519: String,
    index_made_at: Option<i64>,
    now: i64,
}

pub async fn keep_index(
    tx: &mut Tx,
    source: &PluginRegistry,
    index: &ReadIndex<'_>,
    by: &By<'_>,
) -> std::result::Result<(), ComponentError> {
    let c = tx.conn().await?;
    let operator = read_source(c, by).await?;
    lock_scope(c, DEFAULT_COMPONENT_SCOPE).await?;
    let kept: Option<Kept> = sqlx::query_as(
        "SELECT public_key_ed25519, index_made_at, extract(epoch FROM now())::bigint AS now
         FROM plugin_registries WHERE id = $1 AND url = $2 FOR UPDATE",
    )
    .bind(&source.id)
    .bind(&source.url)
    .fetch_optional(&mut *c)
    .await?;
    let kept = kept.ok_or(Error::NotFound)?;
    require_key(&kept.public_key_ed25519)?;
    judge(index.made_at, kept.index_made_at, kept.now)?;
    sqlx::query(
        "UPDATE plugin_registries
         SET index_etag = $2, cached_index_json = $3, synced_at = $4, silence_told_at = NULL,
             date_told_at = CASE WHEN index_made_at > COALESCE($5, 0) THEN date_told_at END,
             index_made_at = GREATEST(index_made_at, $5)
         WHERE id = $1",
    )
    .bind(&source.id)
    .bind(index.etag)
    .bind(index.content)
    .bind(unix_now())
    .bind(index.made_at)
    .execute(&mut *c)
    .await?;
    take_over(tx, &source.id, index.withdrawn, operator).await?;
    authors::take_over(tx, &source.id, index.key_changes, operator).await
}

pub async fn still_current(tx: &mut Tx, source: &PluginRegistry, by: &By<'_>) -> Result<()> {
    let c = tx.conn().await?;
    read_source(c, by).await?;
    sqlx::query("UPDATE plugin_registries SET synced_at = $3, silence_told_at = NULL WHERE id = $1 AND url = $2")
        .bind(&source.id)
        .bind(&source.url)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    Ok(())
}

fn require_key(candidate: &str) -> Result<()> {
    if is_registry_key(candidate) {
        Ok(())
    } else {
        Err(Error::invalid(
            "publicKey",
            "a registry needs its Ed25519 public key (64 hex characters)",
        ))
    }
}

pub async fn list(c: &mut PgConnection) -> Result<Vec<PluginRegistry>> {
    let rows = sqlx::query_as::<_, PluginRegistry>(
        "SELECT id, name, url, public_key_ed25519, enabled, index_etag AS etag, \
         cached_index_json, synced_at, sync_error FROM plugin_registries ORDER BY name ASC",
    )
    .fetch_all(c)
    .await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::without_secrets;

    #[test]
    fn an_address_is_recorded_without_its_password_and_its_question() {
        for (address, recorded) in [
            (
                "http://127.0.0.1:7/index.json",
                "http://127.0.0.1:7/index.json",
            ),
            (
                "https://me:hidden@a.example/x/i.json",
                "https://a.example/x/i.json",
            ),
            (
                "https://a.example/i.json?token=hidden#x",
                "https://a.example/i.json",
            ),
            ("https://me:hidden@a.example", "https://a.example/"),
        ] {
            assert_eq!(without_secrets(address), recorded);
        }
    }
}

use std::collections::HashSet;

use acloud_base::{Ctx, Result};
use acloud_search::{Kind, Ref, Source, document};
use async_trait::async_trait;
use serde_json::Value;
use sqlx::PgConnection;

use crate::capabilities::authorization::{Entry, entries_seen};
use acloud_rights::lens::{PluginLens, PluginRules};

const ENTRIES: &str = "SELECT e.id, e.tenant, e.plugin_id, e.about FROM plugin_search_entries e
    WHERE e.id = ANY($1) AND EXISTS (SELECT 1 FROM plugin_component_live_members m
        JOIN plugin_component_scopes s
            ON s.scope = m.scope AND s.active_generation = m.generation
        WHERE m.plugin_id = e.plugin_id)";
const READABLE: &str = include_str!("../../sql/plugins/readable_entries.sql");

pub(super) struct AppSource;

#[async_trait]
impl Source for AppSource {
    fn kind(&self) -> Kind {
        Kind::Plugin
    }

    async fn places(&self, c: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>> {
        if ctx.actor.token().is_some() {
            return Ok(Vec::new());
        }
        let entries = readable_entries(c, ctx.require_person()?).await?;
        let place = |id| {
            document(Ref {
                kind: Kind::Plugin,
                id,
            })
        };
        Ok(entries.into_iter().map(place).collect())
    }

    async fn visible(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>> {
        if ctx.actor.token().is_some() {
            return Ok(HashSet::new());
        }
        visible_entries(c, ctx.require_person()?, ids).await
    }
}

pub fn subject_pairs(about: &Value) -> Vec<(String, String)> {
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

pub async fn visible_entries(
    connection: &mut PgConnection,
    user: i64,
    ids: &[i64],
) -> Result<HashSet<i64>> {
    let rows: Vec<(i64, String, String, Value)> = sqlx::query_as(ENTRIES)
        .bind(ids)
        .fetch_all(&mut *connection)
        .await?;
    let entries: Vec<Entry> = rows
        .into_iter()
        .map(|(id, tenant, plugin, about)| Entry {
            id,
            tenant,
            plugin,
            subjects: subject_pairs(&about),
        })
        .collect();
    let rules = PluginRules::load(&mut *connection).await?;
    Ok(entries_seen(connection, &rules, &entries, user).await?)
}

pub async fn readable_entries(connection: &mut PgConnection, user: i64) -> Result<Vec<i64>> {
    readable_of(connection, user, None).await
}

pub async fn readable_of(
    connection: &mut PgConnection,
    user: i64,
    app: Option<(&str, &str)>,
) -> Result<Vec<i64>> {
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

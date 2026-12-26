use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use sqlx::{PgConnection, PgPool};

use super::super::Iam;
use super::Shows;
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginKind {
    pub plugin: String,
    pub kind: String,
    pub actions: Vec<String>,
    pub sees: Option<String>,
    pub roles: BTreeMap<String, Vec<String>>,
    pub live: Option<LiveRights>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum LiveRights {
    Shares { read: String, write: String },
    Word(GuardWord),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuardWord {
    Guarded,
}

#[derive(Deserialize)]
struct Declaration {
    kind: String,
    actions: Vec<String>,
    #[serde(default)]
    to_see: Option<String>,
    #[serde(default)]
    roles: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    live: Option<LiveRights>,
}

const ACTIVE: &str = "SELECT m.plugin_id, a.manifest_json -> 'resources'
    FROM plugin_component_members m
    JOIN plugin_component_scopes s ON s.scope = m.scope AND s.active_generation = m.generation
    JOIN plugin_component_artifacts a ON a.plugin_id = m.plugin_id AND a.digest = m.digest
    ORDER BY m.plugin_id";

const ARTIFACTS: &str = "SELECT a.plugin_id, a.digest, a.manifest_json -> 'resources'
    FROM unnest($1::text[], $2::text[]) AS asked (plugin_id, digest)
    JOIN plugin_component_artifacts a USING (plugin_id, digest)";

const DECLARED: &str = include_str!("../../../sql/plugins/declared_kind.sql");

pub(crate) type KindsOf = HashMap<(String, String), Vec<PluginKind>>;

fn declarations(plugin: &str, declared: Option<serde_json::Value>) -> Vec<Declaration> {
    let Some(value) = declared else {
        return Vec::new();
    };
    serde_json::from_value(value).unwrap_or_else(|error| {
        tracing::error!(%plugin, %error, "the resource kinds of a plugin could not be read");
        Vec::new()
    })
}

fn kinds(plugin: &str, declared: Option<serde_json::Value>) -> Vec<PluginKind> {
    declarations(plugin, declared)
        .into_iter()
        .map(|found| PluginKind {
            sees: found.to_see.or_else(|| {
                let view = found.actions.iter().find(|action| *action == "view");
                view.cloned()
            }),
            plugin: plugin.to_owned(),
            kind: found.kind,
            actions: found.actions,
            roles: found.roles,
            live: found.live,
        })
        .collect()
}

pub(crate) fn kind_of(
    plugin: &str,
    declared: Option<&sqlx::types::Json<serde_json::Value>>,
) -> Option<PluginKind> {
    let one = serde_json::Value::Array(vec![declared?.0.clone()]);
    kinds(plugin, Some(one)).pop()
}

impl PluginKind {
    pub(crate) fn shows(&self) -> Shows<'_> {
        (&self.actions, self.sees.as_deref())
    }
}

pub(crate) struct Shown<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub kind: &'a str,
    pub digest: Option<&'a str>,
}

impl Shown<'_> {
    pub(crate) async fn declared(
        &self,
        db: impl sqlx::PgExecutor<'_>,
    ) -> std::result::Result<Option<PluginKind>, sqlx::Error> {
        let found: Option<sqlx::types::Json<serde_json::Value>> = sqlx::query_scalar(DECLARED)
            .bind(self.tenant)
            .bind(self.plugin)
            .bind(self.kind)
            .bind(self.digest)
            .fetch_optional(db)
            .await?;
        Ok(kind_of(self.plugin, found.as_ref()))
    }
}

pub(crate) async fn declared_kinds(
    db: &PgPool,
    plugin: &str,
    digest: &str,
) -> std::result::Result<Vec<PluginKind>, sqlx::Error> {
    let mut found = kinds_of(&mut *db.acquire().await?, &[(plugin, digest)]).await?;
    Ok(found
        .remove(&(plugin.to_owned(), digest.to_owned()))
        .unwrap_or_default())
}

pub(crate) async fn kinds_of(
    conn: &mut PgConnection,
    asked: &[(&str, &str)],
) -> std::result::Result<KindsOf, sqlx::Error> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = asked.iter().copied().unzip();
    let rows: Vec<(String, String, Option<serde_json::Value>)> = sqlx::query_as(ARTIFACTS)
        .bind(plugins)
        .bind(digests)
        .fetch_all(conn)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(plugin, digest, declared)| {
            let found = kinds(&plugin, declared);
            ((plugin, digest), found)
        })
        .collect())
}

pub(crate) async fn active_kinds(db: &PgPool) -> std::result::Result<Vec<PluginKind>, sqlx::Error> {
    let rows: Vec<(String, Option<serde_json::Value>)> =
        sqlx::query_as(ACTIVE).fetch_all(db).await?;
    let mut found: Vec<PluginKind> = Vec::new();
    for (plugin, declared) in rows {
        for kind in kinds(&plugin, declared) {
            let known = found
                .iter()
                .any(|other| other.plugin == kind.plugin && other.kind == kind.kind);
            if !known {
                found.push(kind);
            }
        }
    }
    Ok(found)
}

impl Iam {
    pub async fn plugin_kinds(&self) -> Result<Vec<PluginKind>> {
        Ok(active_kinds(&self.db).await?)
    }
}

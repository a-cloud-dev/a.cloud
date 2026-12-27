use sqlx::{Connection, PgConnection};

use super::generations::{Generation, load_graph};
use super::resolve::{ArtifactRef, Graph};

const STANDING: &str = include_str!("../sql/component_standing.sql");
const KEPT: &str = include_str!("../sql/kept_component_generations.sql");
const ONE_MOMENT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";
const BLOBS: &str = include_str!("../sql/load_component_blobs.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentBlob {
    pub artifact: ArtifactRef,
    pub blob_hash: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct Standing {
    pub revision: i64,
    pub active: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct KeptGeneration {
    pub generation: i64,
    pub created_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Active,
    Number(i64),
}

pub async fn blobs(
    c: &mut PgConnection,
    artifacts: &[ArtifactRef],
) -> acloud_base::Result<Vec<ComponentBlob>> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = artifacts
        .iter()
        .map(|a| (a.plugin.as_str(), a.digest.as_str()))
        .unzip();
    let rows: Vec<(String, String, String)> = sqlx::query_as(BLOBS)
        .bind(plugins)
        .bind(digests)
        .fetch_all(c)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(plugin, digest, blob_hash)| ComponentBlob {
            artifact: ArtifactRef::new(plugin, digest),
            blob_hash,
        })
        .collect())
}

pub async fn standing(c: &mut PgConnection, scope: &str) -> acloud_base::Result<Standing> {
    let found = sqlx::query_as(STANDING)
        .bind(scope)
        .fetch_optional(c)
        .await?;
    Ok(found.unwrap_or_default())
}

pub async fn current(
    snapshot: &mut PgConnection,
    scope: &str,
) -> acloud_base::Result<(i64, Option<Graph>)> {
    let Standing { revision, active } = standing(snapshot, scope).await?;
    let Some(number) = active else {
        return Ok((revision, None));
    };
    let loaded = load_graph(snapshot, scope, number).await?;
    Ok((revision, loaded.map(|(_, graph)| graph)))
}

pub async fn kept(c: &mut PgConnection, scope: &str) -> acloud_base::Result<Vec<KeptGeneration>> {
    Ok(sqlx::query_as(KEPT).bind(scope).fetch_all(c).await?)
}

pub async fn generation(
    c: &mut PgConnection,
    scope: &str,
    which: Which,
) -> acloud_base::Result<Option<Generation>> {
    let mut tx = c.begin_with(ONE_MOMENT).await?;
    let state = standing(&mut tx, scope).await?;
    let number = match which {
        Which::Active => state.active,
        Which::Number(number) => Some(number),
    };
    let Some(number) = number else {
        return Ok(None);
    };
    let loaded = load_graph(&mut tx, scope, number).await?;
    tx.commit().await?;
    Ok(loaded.map(|(rollback_of, graph)| Generation {
        scope: scope.to_owned(),
        generation: number,
        revision: state.revision,
        rollback_of,
        graph,
    }))
}

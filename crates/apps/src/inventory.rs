use serde_json::Value;
use sqlx::PgConnection;

use super::interface::Interface;
use super::resolve::{ComponentEdge, ComponentImport};

const ARTIFACTS: &str = include_str!("../sql/component_inventory.sql");
const GRANTS: &str = include_str!("../sql/component_grant_list.sql");
const APPROVALS: &str = include_str!("../sql/component_approval_list.sql");
const TRUSTED: &str = include_str!("../sql/component_trusted_authorities.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledComponent {
    pub plugin: String,
    pub digest: String,
    pub blob_hash: String,
    pub version: String,
    pub authority: String,
    pub author_key: Option<String>,
    pub is_authority_trusted: bool,
    pub is_enabled: bool,
    pub registry_id: Option<String>,
    pub manifest: Value,
    pub imports: Vec<ComponentImport>,
    pub exports: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ComponentGrantRecord {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub capability: String,
    pub resource: String,
}

#[derive(sqlx::FromRow)]
struct InventoryRow {
    plugin_id: String,
    digest: String,
    blob_hash: String,
    version: String,
    authority: String,
    author_key: Option<String>,
    trusted: bool,
    manifest_json: Value,
    enabled: bool,
    source_registry_id: Option<String>,
    imports: Vec<String>,
    required: Vec<bool>,
    exports: Vec<String>,
}

pub fn component_interface_offers(import: &str, export: &str) -> bool {
    Interface::parse(import)
        .zip(Interface::parse(export))
        .is_some_and(|(wanted, offered)| wanted.is_satisfied_by(&offered))
}

fn installed(row: InventoryRow) -> InstalledComponent {
    InstalledComponent {
        plugin: row.plugin_id,
        digest: row.digest,
        blob_hash: row.blob_hash,
        version: row.version,
        authority: row.authority,
        author_key: row.author_key,
        is_authority_trusted: row.trusted,
        is_enabled: row.enabled,
        registry_id: row.source_registry_id,
        manifest: row.manifest_json,
        imports: row
            .imports
            .into_iter()
            .zip(row.required)
            .map(|(interface, required)| ComponentImport::new(interface, required))
            .collect(),
        exports: row.exports,
    }
}

fn edge(row: (String, String, String, String, String)) -> ComponentEdge {
    let (consumer, consumer_digest, interface, provider, provider_digest) = row;
    ComponentEdge {
        consumer,
        consumer_digest,
        interface,
        provider,
        provider_digest,
    }
}

pub async fn releases(c: &mut PgConnection) -> acloud_base::Result<Vec<InstalledComponent>> {
    let rows: Vec<InventoryRow> = sqlx::query_as(ARTIFACTS).fetch_all(c).await?;
    Ok(rows.into_iter().map(installed).collect())
}

pub async fn trusted(c: &mut PgConnection) -> acloud_base::Result<Vec<String>> {
    Ok(sqlx::query_scalar(TRUSTED).fetch_all(c).await?)
}

pub async fn granted(
    c: &mut PgConnection,
    scope: &str,
) -> acloud_base::Result<Vec<ComponentGrantRecord>> {
    Ok(sqlx::query_as(GRANTS).bind(scope).fetch_all(c).await?)
}

pub async fn approved(
    c: &mut PgConnection,
    scope: &str,
) -> acloud_base::Result<Vec<ComponentEdge>> {
    let rows: Vec<(String, String, String, String, String)> =
        sqlx::query_as(APPROVALS).bind(scope).fetch_all(c).await?;
    Ok(rows.into_iter().map(edge).collect())
}

use serde_json::Value;
use sqlx::PgConnection;

use super::super::Plugins;
use super::error::ComponentError;

const OVERLAP: &str = include_str!("../../../sql/plugins/claim_overlap.sql");
const SERVED: &str = include_str!("../../../sql/plugins/served_path.sql");
const PROPERTIES: &str = include_str!("../../../sql/plugins/principal_properties.sql");
const COMPLIANCE: &str = include_str!("../../../sql/plugins/compliance_words.sql");
const ONE_AT_A_TIME: &str = "LOCK TABLE plugin_claims IN SHARE ROW EXCLUSIVE MODE";
const CLAIM: &str = "INSERT INTO plugin_claims (plugin_id, kind, value) VALUES ($1, $2, $3)
    ON CONFLICT (kind, value) DO NOTHING";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ServedPath {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub claim: String,
    pub redirect: Option<String>,
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct PrincipalClaim {
    #[sqlx(rename = "plugin_id")]
    pub plugin: String,
    pub namespace: String,
    pub name: String,
    pub hrefs: Value,
}

fn wanted(manifest: &Value) -> impl Iterator<Item = (&'static str, String)> {
    let listed = |pointer: &str| {
        manifest
            .pointer(pointer)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let paths = listed("/serves").filter_map(move |one| Some(("path", text(one, "path")?)));
    let properties = listed("/dav/principal").filter_map(move |one| {
        let value = format!("{} {}", text(one, "namespace")?, text(one, "name")?);
        Some(("property", value))
    });
    paths.chain(properties)
}

pub(super) async fn add_claims(
    tx: &mut PgConnection,
    plugin: &str,
    manifest: &Value,
) -> Result<(), ComponentError> {
    let asked: Vec<_> = wanted(manifest).collect();
    if asked.is_empty() {
        return Ok(());
    }
    sqlx::query(ONE_AT_A_TIME).execute(&mut *tx).await?;
    for (kind, value) in asked {
        let holder: Option<(String, String)> = sqlx::query_as(OVERLAP)
            .bind(plugin)
            .bind(kind)
            .bind(&value)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some((holder, held)) = holder {
            return Err(ComponentError::Claimed {
                claim: held,
                plugin: holder,
            });
        }
        sqlx::query(CLAIM)
            .bind(plugin)
            .bind(kind)
            .bind(&value)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

impl Plugins {
    pub async fn served_path(&self, scope: &str, path: &str) -> crate::Result<Option<ServedPath>> {
        Ok(sqlx::query_as(SERVED)
            .bind(scope)
            .bind(path)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn principal_claims(&self, scope: &str) -> crate::Result<Vec<PrincipalClaim>> {
        Ok(sqlx::query_as(PROPERTIES)
            .bind(scope)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn compliance_words(&self, scope: &str) -> crate::Result<Vec<String>> {
        Ok(sqlx::query_scalar(COMPLIANCE)
            .bind(scope)
            .fetch_all(&self.db)
            .await?)
    }
}

use serde_json::Value;
use sqlx::PgConnection;

use super::audit::record;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::secret::unix_now;

const MAX_TEXT: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

impl SettingValue {
    fn json(&self) -> Value {
        match self {
            Self::Text(text) => Value::from(text.clone()),
            Self::Integer(number) => Value::from(*number),
            Self::Boolean(flag) => Value::from(*flag),
        }
    }

    fn typed(kind: &str, value: &Value) -> Option<Self> {
        match kind {
            "text" | "url" | "select" | "folder_picker" => value
                .as_str()
                .filter(|text| text.len() <= MAX_TEXT)
                .map(|text| Self::Text(text.to_owned())),
            "integer" => value.as_i64().map(Self::Integer),
            "boolean" => value.as_bool().map(Self::Boolean),
            _ => None,
        }
    }

    fn declared_default(kind: &str, default: &Value) -> Option<Self> {
        let written = default.as_str()?;
        let value = match kind {
            "integer" => Value::from(written.parse::<i64>().ok()?),
            "boolean" => Value::from(written.parse::<bool>().ok()?),
            _ => Value::from(written),
        };
        Self::typed(kind, &value)
    }
}

fn instance_settings(manifest: &Value) -> Option<&serde_json::Map<String, Value>> {
    manifest.get("config")?.get("instance")?.as_object()
}

pub fn declared_settings(manifest: &Value) -> Vec<(&str, &str)> {
    instance_settings(manifest)
        .map(|declared| {
            declared
                .iter()
                .filter_map(|(name, spec)| Some((name.as_str(), spec.get("type")?.as_str()?)))
                .collect()
        })
        .unwrap_or_default()
}

fn declared<'a>(manifest: &'a Value, name: &str) -> Option<(&'a str, Option<&'a Value>)> {
    let spec = instance_settings(manifest)?.get(name)?;
    Some((spec.get("type")?.as_str()?, spec.get("default")))
}

fn unknown() -> CapabilityError {
    CapabilityError::Invalid("the plugin does not declare this setting".into())
}

fn refuse_secret(kind: &str) -> CapabilityResult<()> {
    if kind == "secret" {
        return Err(CapabilityError::Invalid(
            "secret settings are not available to components".into(),
        ));
    }
    Ok(())
}

impl Capabilities {
    pub async fn setting(
        &self,
        invocation: &Invocation,
        name: &str,
    ) -> CapabilityResult<Option<SettingValue>> {
        let found: Option<(Value, Option<Value>)> = sqlx::query_as(
            "SELECT a.manifest_json, s.value FROM plugin_component_artifacts a
             LEFT JOIN plugin_component_settings s
               ON s.scope = $3 AND s.plugin_id = a.plugin_id AND s.name = $4
             WHERE a.plugin_id = $1 AND a.digest = $2",
        )
        .bind(&invocation.plugin)
        .bind(&invocation.digest)
        .bind(&invocation.scope)
        .bind(name)
        .fetch_optional(&self.db)
        .await?;
        let (manifest, stored) = found.ok_or(CapabilityError::Denied)?;
        let (kind, default) = declared(&manifest, name).ok_or_else(unknown)?;
        refuse_secret(kind)?;
        Ok(stored
            .as_ref()
            .and_then(|value| SettingValue::typed(kind, value))
            .or_else(|| default.and_then(|value| SettingValue::declared_default(kind, value))))
    }

    pub async fn write_setting(
        &self,
        scope: &str,
        plugin: &str,
        name: &str,
        value: Option<&SettingValue>,
        operator: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        require_operator(&mut tx, operator).await?;
        let kinds = declared_kinds(&mut tx, plugin, name).await?;
        for kind in &kinds {
            refuse_secret(kind)?;
        }
        match value {
            Some(value) => {
                let json = value.json();
                if !kinds
                    .iter()
                    .any(|kind| SettingValue::typed(kind, &json).is_some())
                {
                    return Err(CapabilityError::Invalid("wrong type".into()));
                }
                store(&mut tx, scope, plugin, name, json, operator).await?;
            }
            None => remove(&mut tx, scope, plugin, name).await?,
        }
        let details = serde_json::json!({"scope": scope, "name": name});
        record(
            &mut tx,
            Some(operator),
            "component.configure",
            plugin,
            details,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

pub(super) async fn require_operator(
    connection: &mut PgConnection,
    user: i64,
) -> CapabilityResult<()> {
    let is_operator: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND is_admin AND NOT is_disabled)",
    )
    .bind(user)
    .fetch_one(connection)
    .await?;
    if is_operator {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}

async fn declared_kinds(
    connection: &mut PgConnection,
    plugin: &str,
    name: &str,
) -> CapabilityResult<Vec<String>> {
    let manifests: Vec<Value> = sqlx::query_scalar(
        "SELECT manifest_json FROM plugin_component_artifacts WHERE plugin_id = $1",
    )
    .bind(plugin)
    .fetch_all(connection)
    .await?;
    let kinds: Vec<String> = manifests
        .iter()
        .filter_map(|manifest| declared(manifest, name).map(|(kind, _)| kind.to_owned()))
        .collect();
    if kinds.is_empty() {
        return Err(unknown());
    }
    Ok(kinds)
}

async fn store(
    connection: &mut PgConnection,
    scope: &str,
    plugin: &str,
    name: &str,
    value: Value,
    operator: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO plugin_component_settings
         (scope, plugin_id, name, value, updated_by, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope, plugin_id, name) DO UPDATE SET value = excluded.value,
             updated_by = excluded.updated_by, updated_at = excluded.updated_at",
    )
    .bind(scope)
    .bind(plugin)
    .bind(name)
    .bind(value)
    .bind(operator)
    .bind(unix_now())
    .execute(connection)
    .await?;
    Ok(())
}

async fn remove(
    connection: &mut PgConnection,
    scope: &str,
    plugin: &str,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM plugin_component_settings WHERE (scope, plugin_id, name) = ($1, $2, $3)",
    )
    .bind(scope)
    .bind(plugin)
    .bind(name)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) mod wire;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use acloud_base::secret::unix_now;
use acloud_rights::audit::record;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

pub const MAX_SETTING_TEXT: usize = 4096;

const DECLARATIONS_HELD: usize = 256;
const STORED: &str = "SELECT a.xmin::text,
    CASE WHEN a.xmin::text = $5 THEN NULL ELSE a.manifest_json #> '{config,instance}' END,
    s.value
    FROM plugin_component_artifacts a
    LEFT JOIN plugin_component_settings s
      ON s.scope = $3 AND s.plugin_id = a.plugin_id AND s.name = $4
    WHERE a.plugin_id = $1 AND a.digest = $2";
const DECLARED_BY_ANY: &str = "SELECT manifest_json #> ARRAY['config', 'instance', $2]
    FROM plugin_component_artifacts WHERE plugin_id = $1";

type Artifact = (String, String);

#[derive(Clone)]
struct Declared {
    row: String,
    settings: Arc<Value>,
}

#[derive(Clone, Default)]
struct Declarations(Arc<Mutex<HashMap<Artifact, Declared>>>);

impl Declarations {
    fn held(&self, artifact: &Artifact) -> Option<Declared> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(artifact).cloned()
    }

    fn hold(&self, artifact: Artifact, declared: Declared) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if all.len() >= DECLARATIONS_HELD && !all.contains_key(&artifact) {
            all.clear();
        }
        all.insert(artifact, declared);
    }
}

pub type SettingChange = (String, Option<SettingValue>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

impl SettingValue {
    pub fn json(&self) -> Value {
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
                .filter(|text| text.len() <= MAX_SETTING_TEXT)
                .map(|text| Self::Text(text.to_owned())),
            "integer" => value.as_i64().map(Self::Integer),
            "boolean" => value.as_bool().map(Self::Boolean),
            _ => None,
        }
    }

    #[must_use]
    pub fn current(kind: &str, stored: Option<&Value>, default: Option<&Value>) -> Option<Self> {
        stored
            .and_then(|value| Self::typed(kind, value))
            .or_else(|| default.and_then(|value| Self::declared_default(kind, value)))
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

fn declared(spec: &Value) -> Option<(&str, Option<&Value>)> {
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

#[derive(Clone)]
pub struct Settings {
    db: PgPool,
    declarations: Declarations,
}

impl Settings {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            declarations: Declarations::default(),
        }
    }

    pub async fn get(&self, by: &Invocation, name: &str) -> CapabilityResult<Option<SettingValue>> {
        let artifact = (by.plugin.clone(), by.digest.clone());
        let held = self.declarations.held(&artifact);
        let found: Option<(String, Option<Value>, Option<Value>)> = sqlx::query_as(STORED)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(&by.scope)
            .bind(name)
            .bind(held.as_ref().map(|held| held.row.as_str()))
            .fetch_optional(&self.db)
            .await?;
        let (row, read, stored) = found.ok_or(CapabilityError::Denied)?;
        let current = if let Some(held) = held.filter(|held| held.row == row) {
            held
        } else {
            let settings = Arc::new(read.unwrap_or_default());
            let fresh = Declared { row, settings };
            self.declarations.hold(artifact, fresh.clone());
            fresh
        };
        let spec = current.settings.get(name).and_then(declared);
        let (kind, default) = spec.ok_or_else(unknown)?;
        refuse_secret(kind)?;
        Ok(SettingValue::current(kind, stored.as_ref(), default))
    }

    pub async fn write(
        &self,
        scope: &str,
        plugin: &str,
        changes: &[SettingChange],
        operator: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        require_operator(&mut tx, operator).await?;
        for (name, value) in changes {
            write_one(&mut tx, (scope, plugin, name), value.as_ref(), operator).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

pub async fn all(
    c: &mut PgConnection,
    scope: &str,
) -> acloud_base::Result<BTreeMap<String, BTreeMap<String, Value>>> {
    let rows: Vec<(String, String, Value)> = sqlx::query_as(
        "SELECT plugin_id, name, value FROM plugin_component_settings WHERE scope = $1",
    )
    .bind(scope)
    .fetch_all(c)
    .await?;
    let mut found: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    for (plugin, name, value) in rows {
        found.entry(plugin).or_default().insert(name, value);
    }
    Ok(found)
}

async fn write_one(
    connection: &mut PgConnection,
    (scope, plugin, name): (&str, &str, &str),
    value: Option<&SettingValue>,
    operator: i64,
) -> CapabilityResult<()> {
    let kinds = declared_kinds(connection, plugin, name).await?;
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
            store(connection, scope, plugin, name, json, operator).await?;
        }
        None => remove(connection, scope, plugin, name).await?,
    }
    let details = serde_json::json!({"scope": scope, "name": name});
    record(
        connection,
        Some(operator),
        "component.configure",
        plugin,
        details,
    )
    .await?;
    Ok(())
}

pub(crate) async fn require_operator(
    connection: &mut PgConnection,
    user: i64,
) -> CapabilityResult<()> {
    let operator: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM users WHERE id = $1 AND is_admin AND NOT is_disabled FOR SHARE",
    )
    .bind(user)
    .fetch_optional(connection)
    .await?;
    operator.map(drop).ok_or(CapabilityError::Denied)
}

async fn declared_kinds(
    connection: &mut PgConnection,
    plugin: &str,
    name: &str,
) -> CapabilityResult<Vec<String>> {
    let specs: Vec<Option<Value>> = sqlx::query_scalar(DECLARED_BY_ANY)
        .bind(plugin)
        .bind(name)
        .fetch_all(connection)
        .await?;
    let kinds: Vec<String> = specs
        .iter()
        .flatten()
        .filter_map(|spec| declared(spec).map(|(kind, _)| kind.to_owned()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_more_than_the_bound_is_held() {
        let declarations = Declarations::default();
        for number in 0..=DECLARATIONS_HELD * 2 {
            let artifact = ("notes".to_owned(), number.to_string());
            let declared = Declared {
                row: "1".to_owned(),
                settings: Arc::default(),
            };
            declarations.hold(artifact.clone(), declared);
            assert!(declarations.held(&artifact).is_some());
        }
        let held = declarations
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        assert!(held.len() <= DECLARATIONS_HELD);
    }
}

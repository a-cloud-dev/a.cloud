use std::collections::BTreeMap;

use acloud_base::Result;
use serde_json::Value;
use sqlx::PgConnection;

pub const MAX_SETTING_TEXT: usize = 4096;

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

    pub fn fits(&self, kind: &str) -> bool {
        Self::typed(kind, &self.json()).is_some()
    }

    #[must_use]
    pub fn current(kind: &str, stored: Option<&Value>, default: Option<&Value>) -> Option<Self> {
        stored
            .and_then(|value| Self::typed(kind, value))
            .or_else(|| default.and_then(|value| Self::declared_default(kind, value)))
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

pub async fn entered(
    c: &mut PgConnection,
    scope: &str,
) -> Result<BTreeMap<String, BTreeMap<String, Value>>> {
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

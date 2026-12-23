use acloud_core::capabilities::{CapabilityError, NewSecret, SettingValue};
use laravel::prelude::*;
use laravel::validation::Valid;
use serde_json::Value;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::{Failure, Result};
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingInput {
    #[validate(required)]
    name: String,
    #[serde(default)]
    value: Option<Value>,
}

pub(crate) async fn write(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<SettingInput>,
) -> Result<Redirect> {
    let value = input.value.map(setting_value).transpose()?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .configure(&plugin, &input.name, value.as_ref(), operator.user.id)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretInput {
    #[validate(required)]
    name: String,
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    host: Option<String>,
}

pub(crate) async fn keep_secret(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<SecretInput>,
) -> Result<Redirect> {
    let new = match (input.value, input.host) {
        (Some(value), host) => Some(NewSecret {
            value,
            host: host.unwrap_or_default(),
        }),
        (None, None) => None,
        (None, Some(_)) => {
            return Err(Failure::invalid("value", "a key is saved with its address"));
        }
    };
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .keep_secret(&plugin, &input.name, new.as_ref(), operator.user.id)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

fn setting_value(value: Value) -> Result<SettingValue> {
    match value {
        Value::String(text) => Ok(SettingValue::Text(text)),
        Value::Bool(flag) => Ok(SettingValue::Boolean(flag)),
        Value::Number(number) => number
            .as_i64()
            .map(SettingValue::Integer)
            .ok_or_else(|| Failure::invalid("value", "use a whole number")),
        _ => Err(Failure::invalid("value", "use text, a number or a boolean")),
    }
}

pub(crate) fn refused(error: CapabilityError) -> Failure {
    match error {
        CapabilityError::Invalid(reason) | CapabilityError::Limit(reason) => {
            Failure::invalid("value", reason)
        }
        CapabilityError::Denied => Failure::from(laravel::abort(403)),
        CapabilityError::NotFound => Failure::from(laravel::abort(404)),
        CapabilityError::Conflict(reason) => Failure::from(laravel::abort_with(409, reason)),
        CapabilityError::Unavailable => Failure::from(laravel::abort(503)),
    }
}

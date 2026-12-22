use acloud_core::capabilities::{CapabilityError, SettingValue};
use laravel::http::StatusCode;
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
) -> Result<StatusCode> {
    let value = input.value.map(setting_value).transpose()?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .configure(&plugin, &input.name, value.as_ref(), operator.user.id)
        .await
        .map_err(refused)?;
    Ok(StatusCode::NO_CONTENT)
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

fn refused(error: CapabilityError) -> Failure {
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

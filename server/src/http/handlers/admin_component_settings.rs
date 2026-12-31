use std::collections::BTreeMap;

use acloud_apps::settings::SettingChange;
use acloud_catalog::{checked_setting, manifest_of};
use acloud_core::Cloud;
use acloud_platform::NewSecret;
use acloud_plugins::PluginManifest;
use acloud_rights::Error as CapabilityError;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::Value;

use crate::http::handlers::admin_component_views::{management_refusal, runtime_failure};
use crate::http::{Failure, Result};
use crate::services::component_runtime::Engine;
use crate::support::Account;
use crate::support::by;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsInput {
    values: BTreeMap<String, Option<Value>>,
}

pub(crate) async fn write(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<Engine>,
    cloud: Inject<Cloud>,
    input: ValidRequest<SettingsInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let manifest = acloud_apps::installed_app(&mut *cloud.connection().await?, &plugin)
        .await?
        .as_ref()
        .and_then(manifest_of)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let values = checked(&manifest, input.values)?;
    let changes = runtime.changes(by::operator(&operator, &arrived)).await;
    changes
        .map_err(runtime_failure)?
        .configure(&plugin, &values)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

fn checked(
    manifest: &PluginManifest,
    values: BTreeMap<String, Option<Value>>,
) -> Result<Vec<SettingChange>> {
    let mut faults = InvalidInput::new();
    let mut changes = Vec::new();
    for (name, value) in values {
        match checked_setting(manifest, &name, value.as_ref()) {
            Ok(value) => changes.push((name, value)),
            Err(fault) => faults = faults.with(&name, fault),
        }
    }
    if faults.is_empty() {
        Ok(changes)
    } else {
        Err(Failure::from(laravel::Error::from(faults)))
    }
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
    runtime: Inject<Engine>,
    input: ValidRequest<SecretInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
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
    let changes = runtime.changes(by::operator(&operator, &arrived)).await;
    changes
        .map_err(runtime_failure)?
        .keep_secret(&plugin, &input.name, new)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub(crate) fn refused(error: CapabilityError) -> Failure {
    match error {
        CapabilityError::Invalid(reason) | CapabilityError::Limit(reason) => {
            Failure::invalid("value", reason)
        }
        CapabilityError::Refused(refused) => management_refusal(*refused),
        CapabilityError::Denied => Failure::from(laravel::abort(403)),
        CapabilityError::NotFound => Failure::from(laravel::abort(404)),
        CapabilityError::Conflict(reason) => Failure::from(laravel::abort_with(409, reason)),
        CapabilityError::Unavailable => Failure::from(laravel::abort(503)),
    }
}

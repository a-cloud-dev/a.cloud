use acloud_core::Cloud;
use acloud_core::access::{TargetKind, decide};
use acloud_core::plugins::ComponentBinding;
use acloud_plugins::valid_plugin_id;
use axum::Extension;
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryTrustInput {
    trusted: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DesiredInput {
    enabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BindingInput {
    consumer_digest: String,
    provider: String,
    provider_digest: String,
    interface: String,
    approved: bool,
}

fn require_operator(operator: &Account, zone: &ResolvedZone) -> Result<()> {
    // These are installation-wide tables. Their only allowed operator is the
    // installation administrator resolved from Laravel's bound session.
    if !operator.user.is_admin
        || decide(&zone.snapshot, &zone.trust, TargetKind::App, "admin")
            .restriction()
            .is_some()
    {
        return Err(Failure::from(laravel::abort(403)));
    }
    Ok(())
}

pub async fn registry_trust(
    Authenticated(operator): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(registry): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<RegistryTrustInput>,
) -> Result<laravel::http::StatusCode> {
    require_operator(&operator, &zone)?;
    cloud
        .plugins
        .set_component_registry_trust(&registry, input.trusted)
        .await?;
    Ok(laravel::http::StatusCode::NO_CONTENT)
}

pub async fn desired_state(
    Authenticated(operator): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<DesiredInput>,
) -> Result<laravel::http::StatusCode> {
    require_operator(&operator, &zone)?;
    cloud
        .plugins
        .set_component_desired_enabled(&plugin, input.enabled)
        .await?;
    Ok(laravel::http::StatusCode::NO_CONTENT)
}

pub async fn binding_approval(
    Authenticated(operator): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(consumer): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<BindingInput>,
) -> Result<laravel::http::StatusCode> {
    require_operator(&operator, &zone)?;
    let bad_digest = |digest: &str| {
        digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    if !valid_plugin_id(&consumer)
        || !valid_plugin_id(&input.provider)
        || consumer == input.provider
        || bad_digest(&input.consumer_digest)
        || bad_digest(&input.provider_digest)
        || !valid_interface_id(&input.interface)
    {
        return Err(Failure::invalid(
            "binding",
            "expected two distinct plugin IDs, their SHA-256 digests, and a versioned WIT interface",
        ));
    }
    cloud
        .plugins
        .set_component_approval(
            ComponentBinding {
                consumer: &consumer,
                consumer_digest: &input.consumer_digest,
                provider: &input.provider,
                provider_digest: &input.provider_digest,
                interface_id: &input.interface,
            },
            input.approved,
        )
        .await?;
    Ok(laravel::http::StatusCode::NO_CONTENT)
}

fn valid_interface_id(id: &str) -> bool {
    if id.len() > 180 {
        return false;
    }
    let Some((package, rest)) = id.split_once('/') else {
        return false;
    };
    let Some((namespace, package)) = package.split_once(':') else {
        return false;
    };
    let Some((interface, version)) = rest.split_once('@') else {
        return false;
    };
    let wit_name = |name: &str| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    wit_name(namespace)
        && wit_name(package)
        && wit_name(interface)
        && !version.is_empty()
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
}

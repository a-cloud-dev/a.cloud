use std::sync::Arc;

use acloud_core::{
    Cloud,
    access::{TargetKind, TrustContext, decide},
    plugins::ComponentBinding,
};
use axum::Extension;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use bytes::Bytes;
use laravel::{abort, prelude::*, validation::Valid};
use serde_json::{Value, json};

use crate::{
    http::{Failure, Result, middleware::zone::ResolvedZone},
    services::{
        component_packages::{active_pair, approved_pair, require_active},
        component_runtime::{ComponentRequest, ComponentRuntime},
    },
    support::Account,
};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ActivateInput {
    #[validate(required)]
    consumer: String,
    #[validate(required)]
    consumer_digest: String,
    #[validate(required)]
    provider: String,
    #[validate(required)]
    provider_digest: String,
    #[validate(required)]
    interface_id: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct InvokeInput {
    #[validate(required)]
    consumer: String,
    #[validate(required)]
    interface_id: String,
    #[validate(required)]
    path: String,
    #[serde(default)]
    payload: Option<String>,
}

pub async fn activate(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<ActivateInput>,
) -> Result<Json<Value>> {
    edge_policy(
        &cloud,
        account.user.id,
        &zone.trust,
        &input.consumer,
        &input.provider,
    )
    .await
    .map_err(|_| Failure::from(abort(403)))?;
    let binding = ComponentBinding {
        consumer: &input.consumer,
        consumer_digest: &input.consumer_digest,
        provider: &input.provider,
        provider_digest: &input.provider_digest,
        interface_id: &input.interface_id,
    };
    let (revision, pair) = approved_pair(&cloud, binding)
        .await
        .map_err(|_| Failure::from(abort(404)))?;
    let prepared = runtime
        .prepare(
            pair.provider_bytes.into(),
            pair.consumer_bytes.into(),
            input.interface_id.clone(),
        )
        .await
        .map_err(|_| Failure::invalid("binding", "component interface could not be linked"))?;
    runtime
        .preflight(prepared)
        .await
        .map_err(|_| Failure::invalid("binding", "component workload could not be linked"))?;
    edge_policy(
        &cloud,
        account.user.id,
        &zone.trust,
        &input.consumer,
        &input.provider,
    )
    .await
    .map_err(|_| Failure::from(abort(403)))?;
    if !cloud
        .plugins
        .activate_component_binding(binding, revision)
        .await?
    {
        return Err(Failure::from(abort(409)));
    }
    Ok(Json(json!({"active": true})))
}

pub async fn invoke(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<InvokeInput>,
) -> Result<Json<Value>> {
    if !account.user.is_admin || account.user.is_disabled {
        return Err(Failure::from(abort(403)));
    }
    let path = internal_path(&input.path)?;
    let pair = active_pair(&cloud, &input.consumer, &input.interface_id)
        .await
        .map_err(|_| Failure::from(abort(404)))?;
    let selected = Arc::new(pair.snapshot);
    let (account_id, trust) = (account.user.id, Arc::new(zone.trust));
    let cloud = Arc::new((*cloud).clone());
    edge_policy(
        &cloud,
        account_id,
        &trust,
        &selected.consumer,
        &selected.provider,
    )
    .await
    .map_err(|_| Failure::from(abort(403)))?;
    let binding = runtime
        .prepare(
            pair.provider_bytes.into(),
            pair.consumer_bytes.into(),
            input.interface_id,
        )
        .await
        .map_err(|_| Failure::invalid("binding", "component interface could not be linked"))?;
    let request = ComponentRequest {
        method: http::Method::POST,
        path,
        body: Bytes::from(input.payload.unwrap_or_default()),
    };
    let response = runtime
        .invoke(binding, request, move || {
            let cloud = cloud.clone();
            let trust = trust.clone();
            let selected = selected.clone();
            async move {
                edge_policy(
                    &cloud,
                    account_id,
                    &trust,
                    &selected.consumer,
                    &selected.provider,
                )
                .await
                .map_err(|_| InvocationDenied)?;
                require_active(&cloud, &selected)
                    .await
                    .map_err(|_| InvocationDenied)?;
                Ok(())
            }
        })
        .await
        .map_err(|error| dispatch_failure(&error))?;
    Ok(Json(
        json!({"status": response.status.as_u16(), "bodyBase64": STANDARD.encode(response.body)}),
    ))
}

fn internal_path(path: &str) -> Result<http::uri::PathAndQuery> {
    let refused = || Failure::invalid("path", "invalid internal path");
    if path.len() > 2048 || !path.starts_with('/') || path.starts_with("//") {
        return Err(refused());
    }
    path.parse().map_err(|_| refused())
}

fn dispatch_failure(error: &anyhow::Error) -> Failure {
    if error.downcast_ref::<InvocationDenied>().is_some() {
        Failure::from(abort(403))
    } else {
        Failure::from(abort(502))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("component invocation authority changed")]
struct InvocationDenied;

async fn edge_policy(
    cloud: &Cloud,
    actor_id: i64,
    request_zone: &TrustContext,
    consumer: &str,
    provider: &str,
) -> anyhow::Result<()> {
    let actor = cloud.users.find(actor_id).await?;
    anyhow::ensure!(
        actor.is_admin && !actor.is_disabled,
        "actor is no longer an active administrator"
    );
    let snapshot = cloud.access.snapshot().await?;
    let zone = snapshot
        .zones
        .iter()
        .find(|zone| zone.id == request_zone.zone_id)
        .ok_or(InvocationDenied)?;
    let trust = TrustContext {
        zone_id: zone.id.clone(),
        zone_label: zone.label.clone(),
        rank: zone.rank,
        bound_by_container: request_zone.bound_by_container,
    };
    anyhow::ensure!(
        decide(&snapshot, &trust, TargetKind::App, "admin")
            .restriction()
            .is_none(),
        "administrator operations are restricted in this zone"
    );
    for plugin in [consumer, provider] {
        anyhow::ensure!(
            decide(&snapshot, &trust, TargetKind::Plugin, plugin)
                .restriction()
                .is_none(),
            "component is restricted in this zone"
        );
    }
    Ok(())
}

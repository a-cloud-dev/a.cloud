use acloud_api::{ExposurePolicyView, NetworkAdminView, NetworkZoneView, ZoneSummary};
use acloud_core::Cloud;
use acloud_core::access::{
    ExposurePolicy, NetworkZone, OutsideUi, TargetKind, TrustContext, ZoneSnapshot,
};
use axum::Extension;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::config::ClusterConfig;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;

#[laravel::input]
#[serde(rename_all = "camelCase")]
pub struct ZoneInput {
    #[validate(required.message("required"))]
    id: String,
    #[validate(required.message("required"))]
    label: String,
    rank: i32,
    #[serde(default)]
    cidrs: Vec<String>,
    #[serde(default)]
    proxy_header_value: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ZonesInput {
    #[serde(default)]
    zones: Vec<ZoneInput>,
}

#[laravel::input]
#[serde(rename_all = "camelCase")]
pub struct PolicyInput {
    #[validate(required.message("required"))]
    target_kind: String,
    #[validate(required.message("required"))]
    target_id: String,
    #[validate(required.message("required"))]
    min_zone_id: String,
    #[validate(required.message("required"))]
    outside_ui: String,
    #[serde(default)]
    mask_metadata: bool,
    #[serde(default)]
    allow_cross_zone_write_only: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct PoliciesInput {
    #[serde(default)]
    policies: Vec<PolicyInput>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RefusedInput {
    #[serde(default)]
    refused: Vec<String>,
}

fn build_view(
    snapshot: &ZoneSnapshot,
    trust: &TrustContext,
    cloud: &Cloud,
    cluster: &ClusterConfig,
) -> NetworkAdminView {
    let zones = snapshot
        .zones
        .iter()
        .map(|z| NetworkZoneView {
            id: z.id.clone(),
            label: z.label.clone(),
            rank: z.rank,
            cidrs: z.cidrs.clone(),
            proxy_header_value: z.proxy_header_value.clone(),
        })
        .collect();
    let policies = snapshot
        .policies
        .values()
        .map(|p| ExposurePolicyView {
            target_kind: p.target_kind.as_str().to_owned(),
            target_id: p.target_id.clone(),
            min_zone_id: p.min_zone_id.clone(),
            outside_ui: p.outside_ui.as_str().to_owned(),
            mask_metadata: p.mask_metadata,
            allow_cross_zone_write_only: p.allow_cross_zone_write_only,
        })
        .collect();
    NetworkAdminView {
        current_zone: ZoneSummary {
            id: trust.zone_id.clone(),
            label: trust.zone_label.clone(),
            rank: trust.rank,
        },
        bound_by_container: trust.bound_by_container,
        zones,
        policies,
        refused: snapshot.refused.iter().map(ToString::to_string).collect(),
        roles: cluster.role_list(),
        blob_backend: cloud.blobs.backend_name().to_owned(),
        event_bus: cloud.events.backend_name().to_owned(),
    }
}

pub async fn show(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Page> {
    let network = build_view(&resolved.snapshot, &resolved.trust, &cloud, &cluster);
    Ok(inertia::render("admin/Network", props! { network }))
}

pub async fn update_zones(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ZonesInput>,
) -> Result<Json<NetworkAdminView>> {
    let zones: Vec<NetworkZone> = input
        .zones
        .into_iter()
        .map(|z| NetworkZone {
            id: z.id.trim().to_ascii_lowercase(),
            label: z.label.trim().to_owned(),
            rank: z.rank,
            cidrs: z
                .cidrs
                .into_iter()
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty())
                .collect(),
            proxy_header_value: z
                .proxy_header_value
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_owned(),
        })
        .collect();
    let snapshot = cloud.access.save_zones(&zones).await?;
    Ok(Json(build_view(
        &snapshot,
        &resolved.trust,
        &cloud,
        &cluster,
    )))
}

pub async fn update_policies(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<PoliciesInput>,
) -> Result<Json<NetworkAdminView>> {
    let mut policies = Vec::with_capacity(input.policies.len());
    for entry in input.policies {
        let target_kind = TargetKind::parse(&entry.target_kind)
            .ok_or_else(|| Failure::invalid("policies", "invalid target kind"))?;
        let outside_ui = OutsideUi::parse(&entry.outside_ui)
            .ok_or_else(|| Failure::invalid("policies", "invalid outside_ui mode"))?;
        policies.push(ExposurePolicy {
            target_kind,
            target_id: entry.target_id.trim().to_ascii_lowercase(),
            min_zone_id: entry.min_zone_id.trim().to_ascii_lowercase(),
            outside_ui,
            mask_metadata: entry.mask_metadata,
            allow_cross_zone_write_only: entry.allow_cross_zone_write_only,
        });
    }
    let snapshot = cloud.access.save_policies(&policies).await?;
    Ok(Json(build_view(
        &snapshot,
        &resolved.trust,
        &cloud,
        &cluster,
    )))
}

pub async fn update_refused(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<RefusedInput>,
) -> Result<Json<NetworkAdminView>> {
    let snapshot = cloud.access.save_refused(&input.refused).await?;
    Ok(Json(build_view(
        &snapshot,
        &resolved.trust,
        &cloud,
        &cluster,
    )))
}

use std::collections::BTreeMap;
use std::sync::Arc;

use acloud_api::{
    AccessContextView, TargetAccessState, TargetAccessView, ZoneRestrictedError, ZoneSummary,
};
use acloud_core::Cloud;
use acloud_rights::zones::{
    AccessDecision, Origin, SUITE_APPS, TargetKind, TrustContext, ZoneSnapshot, decide,
};
use laravel::http::{Json, Next, Request, Response, StatusCode, middleware};

use crate::config::ClusterConfig;

const PATH_APPS: [(&str, &str); 6] = [
    ("/files", "files"),
    ("/versions", "files"),
    ("/ai", "ai"),
    ("/admin", "admin"),
    ("/store", "admin"),
    ("/manage", "admin"),
];

pub fn app_of_path(path: &str) -> Option<&'static str> {
    PATH_APPS
        .iter()
        .find(|(prefix, _)| {
            path.strip_prefix(*prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .map(|(_, app)| *app)
}

pub fn origin_of(request: &Request, cluster: &ClusterConfig) -> Origin {
    let header = cluster
        .trust_zone_header
        .then(|| request.header(&cluster.zone_header))
        .flatten();
    Origin {
        fixed_zone: cluster.effective_zone(),
        proxy_header: header.map(ToString::to_string),
        address: Some(request.ip()),
    }
}

pub async fn resolve_request_trust(
    request: &Request,
    cloud: &Cloud,
    cluster: &ClusterConfig,
) -> laravel::Result<(Arc<ZoneSnapshot>, TrustContext)> {
    let snapshot = cloud
        .access
        .snapshot()
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
    let trust = origin_of(request, cluster).trust(&snapshot);
    Ok((snapshot, trust))
}

pub async fn is_restricted(request: &Request, plugin: &str) -> laravel::Result<bool> {
    let cluster = laravel::config().section::<ClusterConfig>().clone();
    let cloud = laravel::resolve::<Cloud>().await?;
    let (snapshot, trust) = resolve_request_trust(request, &cloud, &cluster).await?;
    Ok([TargetKind::App, TargetKind::Plugin]
        .into_iter()
        .any(|kind| {
            decide(&snapshot, &trust, kind, plugin)
                .restriction()
                .is_some()
        }))
}

pub fn access_context_view(snapshot: &ZoneSnapshot, trust: &TrustContext) -> AccessContextView {
    let mut apps = BTreeMap::new();
    for app in SUITE_APPS {
        apps.insert(
            app.to_owned(),
            target_view(decide(snapshot, trust, TargetKind::App, app)),
        );
    }
    let mut plugins = BTreeMap::new();
    for (kind, id) in snapshot.policies.keys() {
        if *kind == TargetKind::Plugin {
            plugins.insert(
                id.clone(),
                target_view(decide(snapshot, trust, TargetKind::Plugin, id)),
            );
        }
    }
    AccessContextView {
        zone: ZoneSummary {
            id: trust.zone_id.clone(),
            label: trust.zone_label.clone(),
            rank: trust.rank,
        },
        apps,
        plugins,
    }
}

fn target_view(decision: AccessDecision) -> TargetAccessView {
    match decision {
        AccessDecision::Allowed => TargetAccessView {
            state: TargetAccessState::Allowed,
            required_zone: None,
            zone_label: None,
        },
        AccessDecision::Locked {
            required_zone,
            zone_label,
            ..
        } => TargetAccessView {
            state: TargetAccessState::Locked,
            required_zone: Some(required_zone),
            zone_label: Some(zone_label),
        },
        AccessDecision::Hidden {
            required_zone,
            zone_label,
            ..
        } => TargetAccessView {
            state: TargetAccessState::Hidden,
            required_zone: Some(required_zone),
            zone_label: Some(zone_label),
        },
    }
}

pub fn zone_restricted_response(
    target: &str,
    required_zone: String,
    zone_label: String,
) -> Response {
    let body = ZoneRestrictedError {
        code: "zone_restricted".to_owned(),
        target: target.to_owned(),
        required_zone: required_zone.clone(),
        zone_label,
    };
    let mut response = Response::new((StatusCode::FORBIDDEN, Json(body)));
    if let Ok(value) = laravel::http::HeaderValue::from_str(&required_zone) {
        response
            .headers_mut()
            .insert("x-acloud-zone-restricted", value);
    }
    response
}

#[derive(Clone)]
pub struct ResolvedZone {
    pub snapshot: Arc<ZoneSnapshot>,
    pub trust: TrustContext,
    pub origin: Origin,
}

#[middleware]
pub async fn ensure_zone_access(mut request: Request, next: Next) -> laravel::Result<Response> {
    let cluster = laravel::config().section::<ClusterConfig>().clone();
    if let Some(app) = app_of_path(request.path())
        && !cluster.has_role(app)
    {
        return Err(laravel::abort(404));
    }
    let cloud = laravel::resolve::<Cloud>().await?;
    let (snapshot, trust) = resolve_request_trust(&request, &cloud, &cluster).await?;
    let origin = origin_of(&request, &cluster);
    request.extensions_mut().insert(ResolvedZone {
        snapshot: Arc::clone(&snapshot),
        trust: trust.clone(),
        origin,
    });
    if let Some(app) = app_of_path(request.path())
        && let Some((required_zone, zone_label, _)) =
            decide(&snapshot, &trust, TargetKind::App, app).restriction()
    {
        return Ok(zone_restricted_response(
            app,
            required_zone.to_owned(),
            zone_label.to_owned(),
        ));
    }
    Ok(next.run(request).await)
}

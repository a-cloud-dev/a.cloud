use std::collections::BTreeMap;
use std::sync::Arc;

use acloud_api::{
    AccessContextView, ResourceAccess, TargetAccessState, TargetAccessView, ZoneRestrictedError,
    ZoneSummary,
};
use acloud_core::Cloud;
use acloud_core::access::{
    AccessDecision, SUITE_APPS, TargetKind, TrustContext, ZoneSnapshot, decide, resolve_trust,
};
use laravel::http::{Json, Next, Request, Response, StatusCode, middleware};

use crate::config::ClusterConfig;

const PATH_APPS: [(&str, &str); 14] = [
    ("/files", "files"),
    ("/versions", "files"),
    ("/office", "office"),
    ("/calendar", "calendar"),
    ("/chat", "chat"),
    ("/_matrix", "chat"),
    ("/meet", "meet"),
    ("/contacts", "contacts"),
    ("/wiki", "wiki"),
    ("/mail", "mail"),
    ("/projects", "projects"),
    ("/ai", "ai"),
    ("/admin", "admin"),
    ("/store", "admin"),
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
    let fixed_zone = cluster.effective_zone();
    let header_value = cluster
        .trust_zone_header
        .then(|| request.header(&cluster.zone_header))
        .flatten();
    let trust = resolve_trust(
        &snapshot,
        fixed_zone.as_deref(),
        header_value,
        Some(request.ip()),
    );
    Ok((snapshot, trust))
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

pub fn resource_access_for(
    snapshot: &ZoneSnapshot,
    trust: &TrustContext,
    target_kind: TargetKind,
    target_id: &str,
) -> (ResourceAccess, bool) {
    match decide(snapshot, trust, target_kind, target_id) {
        AccessDecision::Allowed => (ResourceAccess::Available, false),
        AccessDecision::Locked {
            required_zone,
            zone_label,
            mask_metadata,
        }
        | AccessDecision::Hidden {
            required_zone,
            zone_label,
            mask_metadata,
        } => (
            ResourceAccess::ZoneRestricted {
                required_zone,
                zone_label,
            },
            mask_metadata,
        ),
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
    request.extensions_mut().insert(ResolvedZone {
        snapshot: Arc::clone(&snapshot),
        trust: trust.clone(),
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

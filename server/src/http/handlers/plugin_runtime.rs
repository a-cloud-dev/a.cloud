use acloud_api::{
    PluginEntityLinkView, PluginEntityLinksResponse, PluginMountView, PluginMountsResponse,
    PluginSlotsResponse, ResourceAccess,
};
use acloud_core::Cloud;
use acloud_core::access::{AccessDecision, TargetKind, decide};
use acloud_plugins::{PluginError, PluginManager};
use axum::Extension;
use axum::body::Bytes;
use laravel::http::{StatusCode, header};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::admin_store_views::{installed_view, suite_home};
use crate::http::middleware::zone::{self, ResolvedZone};
use crate::http::{Failure, Result};
use crate::support::Account;

fn map_runtime_response(error: PluginError) -> Result<Response> {
    match error {
        PluginError::ZoneRestricted {
            required_zone,
            zone_label,
        } => Ok(zone::zone_restricted_response(
            "plugin",
            required_zone,
            zone_label,
        )),
        PluginError::CapabilityDenied(msg) => Err(Failure::from(laravel::abort_with(403, msg))),
        PluginError::NotFound(_) => Err(Failure::from(laravel::abort(404))),
        PluginError::FuelExhausted => Err(Failure::from(laravel::abort_with(
            504,
            "plugin execution exceeded fuel limit",
        ))),
        PluginError::Core(err) => Err(Failure::from(err)),
        other => Err(Failure::from(laravel::Error::new(500, other))),
    }
}

pub async fn app_root(
    Authenticated(_account): Authenticated<Account>,
    Params(plugin): Params<String>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Response> {
    render_app(&plugin, String::new(), &cloud, &resolved).await
}

pub async fn app_path(
    Authenticated(_account): Authenticated<Account>,
    Params((plugin, path)): Params<(String, String)>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Response> {
    render_app(&plugin, path, &cloud, &resolved).await
}

async fn render_app(
    plugin_id: &str,
    path: String,
    cloud: &Cloud,
    resolved: &ResolvedZone,
) -> Result<Response> {
    if let Some((required_zone, zone_label, _)) = decide(
        &resolved.snapshot,
        &resolved.trust,
        TargetKind::Plugin,
        plugin_id,
    )
    .restriction()
    {
        return Ok(zone::zone_restricted_response(
            plugin_id,
            required_zone.to_owned(),
            zone_label.to_owned(),
        ));
    }
    if path.is_empty()
        && let Some(home) = suite_home(plugin_id)
    {
        return Ok(Redirect::to(home).into_response());
    }
    let record = cloud
        .plugins
        .get_plugin(plugin_id)
        .await?
        .filter(|p| p.enabled)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let plugin = installed_view(&record, &[]);
    Ok(inertia::render("plugins/App", props! { plugin, path }).into_response())
}

pub async fn action(
    Authenticated(account): Authenticated<Account>,
    Params(plugin): Params<String>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
    bytes: Bytes,
) -> Result<Response> {
    let body: acloud_api::PluginActionRequest = serde_json::from_slice(&bytes)
        .map_err(|error| Failure::invalid("payload", error.to_string()))?;
    match manager
        .invoke_with_actor(
            Some(account.user.id),
            &plugin,
            &body.action,
            &body.payload,
            None,
            (&resolved.snapshot, &resolved.trust),
        )
        .await
    {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(error) => map_runtime_response(error),
    }
}

pub async fn webhook(
    Params((plugin, hook)): Params<(String, String)>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
    bytes: Bytes,
) -> Result<Response> {
    let payload: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    match manager
        .invoke(
            &plugin,
            &format!("webhook:{hook}"),
            &payload,
            None,
            &resolved.snapshot,
            &resolved.trust,
        )
        .await
    {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(error) => map_runtime_response(error),
    }
}

pub async fn public_get(
    Params((plugin, path)): Params<(String, String)>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Response> {
    if let Some((required_zone, zone_label, _)) = decide(
        &resolved.snapshot,
        &resolved.trust,
        TargetKind::Plugin,
        &plugin,
    )
    .restriction()
    {
        return Ok(zone::zone_restricted_response(
            &plugin,
            required_zone.to_owned(),
            zone_label.to_owned(),
        ));
    }
    let record = cloud
        .plugins
        .get_plugin(&plugin)
        .await?
        .filter(|p| p.enabled)
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;
    let view = installed_view(&record, &[]);
    let data = json!({});
    Ok(inertia::render("plugins/Public", props! { plugin => view, path, data }).into_response())
}

pub async fn public_post(
    Params((plugin, path)): Params<(String, String)>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
    bytes: Bytes,
) -> Result<Response> {
    let payload: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    match manager
        .invoke(
            &plugin,
            &format!("public:{path}"),
            &payload,
            None,
            &resolved.snapshot,
            &resolved.trust,
        )
        .await
    {
        Ok(resp) => {
            if resolved
                .snapshot
                .policies
                .get(&(TargetKind::Plugin, plugin.clone()))
                .is_some_and(|p| p.allow_cross_zone_write_only)
            {
                let _ = cloud
                    .plugins
                    .enqueue_outbox(
                        &plugin,
                        "vpn",
                        &format!("public:{path}"),
                        &json!({"path": path, "payload": payload, "result": resp.data}),
                    )
                    .await;
            }
            Ok(Json(resp).into_response())
        }
        Err(error) => map_runtime_response(error),
    }
}

pub async fn asset(
    Params((plugin, version, file)): Params<(String, String, String)>,
    manager: Inject<PluginManager>,
) -> Result<Response> {
    let bytes = manager
        .read_asset(&plugin, &version, &file)
        .await
        .map_err(|_| Failure::from(laravel::abort(404)))?;
    let mime = asset_mime(&file);
    let mut response = Response::new((StatusCode::OK, bytes));
    if let Ok(ct) = laravel::http::HeaderValue::from_str(mime) {
        response.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        laravel::http::HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        laravel::http::HeaderValue::from_static(asset_csp(&file)),
    );
    Ok(response)
}

fn asset_csp(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "js" | "mjs" | "wasm" => {
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'"
        }
        _ => {
            "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval' blob:; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'"
        }
    }
}

fn asset_mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "svg" => "image/svg+xml",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "webp" => "image/webp",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[laravel::query]
pub struct SlotsQuery {
    #[default]
    target: String,
}

#[laravel::query]
pub struct LinksQuery {
    #[default]
    #[serde(rename = "targetKind")]
    target_kind: String,
    #[default]
    #[serde(rename = "targetIds")]
    target_ids: String,
}

fn decision_to_access(decision: AccessDecision) -> Option<(ResourceAccess, bool)> {
    match decision {
        AccessDecision::Allowed => Some((ResourceAccess::Available, false)),
        AccessDecision::Hidden { .. } => None,
        AccessDecision::Locked {
            required_zone,
            zone_label,
            mask_metadata,
        } => Some((
            ResourceAccess::ZoneRestricted {
                required_zone,
                zone_label,
            },
            mask_metadata,
        )),
    }
}

pub async fn slots(
    Authenticated(_account): Authenticated<Account>,
    Query(query): Query<SlotsQuery>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Json<PluginSlotsResponse>> {
    let slots = manager
        .slots_for_target(query.target.trim(), &resolved.snapshot, &resolved.trust)
        .await
        .map_err(|error| Failure::from(laravel::Error::new(500, error)))?;
    Ok(Json(PluginSlotsResponse { slots }))
}

pub async fn links(
    Authenticated(_account): Authenticated<Account>,
    Query(query): Query<LinksQuery>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Json<PluginEntityLinksResponse>> {
    let ids: Vec<String> = query
        .target_ids
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .take(100)
        .map(str::to_owned)
        .collect();
    let rows = cloud
        .plugins
        .list_entity_links(query.target_kind.trim(), &ids)
        .await?;
    let mut links = Vec::with_capacity(rows.len());
    for row in rows {
        let Some((access, masked)) = decision_to_access(decide(
            &resolved.snapshot,
            &resolved.trust,
            TargetKind::Plugin,
            &row.plugin_id,
        )) else {
            continue;
        };
        links.push(PluginEntityLinkView {
            id: row.id,
            plugin_id: row.plugin_id,
            target_kind: row.target_kind,
            target_id: row.target_id,
            external_kind: row.external_kind,
            external_id: if masked {
                String::new()
            } else {
                row.external_id
            },
            title: if masked { String::new() } else { row.title },
            status: if masked { String::new() } else { row.status },
            tone: row.tone,
            url: if masked { None } else { row.url },
            meta: if masked { json!({}) } else { row.meta_json },
            access,
        });
    }
    Ok(Json(PluginEntityLinksResponse { links }))
}

pub async fn mounts(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Json<PluginMountsResponse>> {
    let rows = cloud.plugins.list_mounts(account.user.id).await?;
    let mut mounts = Vec::with_capacity(rows.len());
    for row in rows {
        let Some((access, _)) = decision_to_access(decide(
            &resolved.snapshot,
            &resolved.trust,
            TargetKind::Plugin,
            &row.plugin_id,
        )) else {
            continue;
        };
        mounts.push(PluginMountView {
            id: row.id,
            plugin_id: row.plugin_id,
            mount_key: row.mount_key,
            display_name: row.display_name,
            icon: row.icon,
            access,
        });
    }
    Ok(Json(PluginMountsResponse { mounts }))
}

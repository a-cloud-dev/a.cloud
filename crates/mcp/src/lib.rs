mod apps;
mod args;
mod auth;
mod ctx;
mod outcome;
mod reading;
mod server;
mod suite;
mod tools;
mod untrusted;
mod writing;

use std::sync::Arc;

use acloud_core::Cloud;
use axum::Json;
use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::get;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde_json::{Value, json};

pub use apps::{AppRefusal, AppReply, AppTool, AppTools};
use auth::Guard;
use server::AgentServer;

pub const PATH: &str = "/mcp";
pub const METADATA_PATH: &str = "/.well-known/oauth-protected-resource";

fn authority(app_url: &str) -> String {
    app_url
        .split_once("://")
        .map_or(app_url, |(_, rest)| rest)
        .trim_end_matches('/')
        .to_owned()
}

fn hosts(app_url: &str) -> Vec<String> {
    let authority = authority(app_url);
    let bare = authority
        .rsplit_once(':')
        .map_or(authority.as_str(), |(host, port)| {
            if port.chars().all(|c| c.is_ascii_digit()) {
                host
            } else {
                authority.as_str()
            }
        });
    vec![authority.clone(), bare.to_owned()]
}

fn metadata(app_url: &str) -> Value {
    let base = app_url.trim_end_matches('/');
    json!({
        "resource": format!("{base}{PATH}"),
        "bearer_methods_supported": ["header"],
        "scopes_supported": ["read", "write"],
        "resource_name": "a.cloud files for agents",
        "resource_documentation": format!("{base}/account/agents"),
    })
}

pub fn router(cloud: Cloud, app_url: &str, apps: Option<Arc<dyn AppTools>>) -> Router {
    let served = AgentServer {
        cloud: cloud.clone(),
        apps,
    };
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(hosts(app_url));
    let service = StreamableHttpService::new(
        move || Ok(served.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let guard = Guard {
        cloud,
        app_url: app_url.to_owned(),
    };
    let document = metadata(app_url);
    Router::new()
        .nest_service(PATH, service)
        .layer(from_fn_with_state(guard, auth::require_agent))
        .route(
            METADATA_PATH,
            get({
                let document = document.clone();
                move || async move { Json(document) }
            }),
        )
        .route(
            &format!("{METADATA_PATH}{PATH}"),
            get(move || async move { Json(document) }),
        )
}

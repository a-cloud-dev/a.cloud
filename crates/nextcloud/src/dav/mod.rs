mod auth;
mod chunking;
mod conditions;
mod date;
mod declared;
mod dispatch;
mod error;
mod files_row;
mod files_row_extras;
mod get;
mod headers;
mod ifheader;
mod instance;
mod known;
mod locking;
mod locks;
mod meta;
mod ops;
mod path;
mod permissions;
mod propfind;
mod proppatch;
mod props;
mod put;
mod range;
mod render;
mod report;
mod resolve;
mod rows;
mod search;
mod state;
mod trash;
mod xml;

use std::sync::Arc;

use acloud_core::Cloud;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::any;

pub use declared::{Claimed, Discovery};
pub(crate) use files_row::has_preview;
pub use instance::instance_id;
pub(crate) use resolve::{entry_path, trails};

const RETRY_SECONDS: &str = "5";
const MOUNTS: [&str; 6] = [
    "/remote.php/dav",
    "/remote.php/dav/",
    "/remote.php/dav/{*path}",
    "/remote.php/webdav",
    "/remote.php/webdav/",
    "/remote.php/webdav/{*path}",
];

pub fn router(cloud: Cloud) -> Router {
    mounted(cloud.clone(), state::Dav::new(cloud))
}

pub fn router_with(cloud: Cloud, discovery: Arc<dyn Discovery>) -> Router {
    mounted(cloud.clone(), state::Dav::new(cloud).discovering(discovery))
}

fn mounted(cloud: Cloud, dav: state::Dav) -> Router {
    let dav = Arc::new(dav);
    MOUNTS
        .iter()
        .fold(Router::new(), |router, mount| {
            router.route(mount, any(dispatch::handle))
        })
        .with_state(dav)
        .layer(from_fn_with_state(cloud, answer_while_on))
}

async fn answer_while_on(State(cloud): State<Cloud>, request: Request, next: Next) -> Response {
    match cloud.instance.nextcloud_clients().await {
        Ok(true) => next.run(request).await,
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(%error, "whether Nextcloud clients are served could not be read");
            let retry = [(header::RETRY_AFTER, RETRY_SECONDS)];
            (StatusCode::SERVICE_UNAVAILABLE, retry).into_response()
        }
    }
}

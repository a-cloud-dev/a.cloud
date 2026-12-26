use laravel::prelude::*;

use crate::config::NextcloudConfig;
use crate::version;

pub async fn reachable() -> StatusCode {
    StatusCode::NO_CONTENT
}

pub async fn show(config: laravel::config::Section<NextcloudConfig>) -> Response {
    (
        [("access-control-allow-origin", "*")],
        Json(version::status(&config.product_name)),
    )
        .into_response()
}

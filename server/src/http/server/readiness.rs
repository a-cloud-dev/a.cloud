use acloud_core::Cloud;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

const READY: &str = "/up";
const LEAVING: &str = "this server is about to stop and takes no new visitors";

pub(super) async fn refuse_when_leaving(
    State(cloud): State<Cloud>,
    request: Request,
    next: Next,
) -> Response {
    if request.uri().path() == READY && cloud.servers.is_leaving() {
        return (StatusCode::SERVICE_UNAVAILABLE, LEAVING).into_response();
    }
    next.run(request).await
}

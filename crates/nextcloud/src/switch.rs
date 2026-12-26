use acloud_base::Result;
use acloud_core::Cloud;
use axum::Router;
use axum::extract::State;
use axum::http::header;
use axum::middleware::from_fn_with_state;
use axum::response::IntoResponse as _;
use laravel::http::{Next, Request, Response, StatusCode, middleware};

const RETRY_SECONDS: &str = "5";
const ROOTS: [&str; 8] = [
    "/index.php",
    "/ocs",
    "/status.php",
    "/login/v2",
    "/avatar",
    "/core/preview",
    "/core/preview.png",
    "/.well-known/webfinger",
];

pub fn is_ours(path: &str) -> bool {
    ROOTS.iter().any(|root| {
        path.strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

pub async fn is_closed(cloud: &Cloud, path: &str) -> Result<bool> {
    Ok(is_ours(path) && !cloud.instance.nextcloud_clients().await?)
}

#[middleware]
pub async fn closed_while_off(request: Request, next: Next) -> laravel::Result<Response> {
    if is_ours(request.path())
        && is_closed(&*laravel::resolve::<Cloud>().await?, request.path()).await?
    {
        return Ok(Response::new(StatusCode::NOT_FOUND));
    }
    Ok(next.run(request).await)
}

pub fn while_on(router: Router, cloud: Cloud) -> Router {
    router.layer(from_fn_with_state(cloud, answer_while_on))
}

async fn answer_while_on(
    State(cloud): State<Cloud>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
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

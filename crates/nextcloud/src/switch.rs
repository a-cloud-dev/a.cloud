use acloud_base::Result;
use acloud_core::Cloud;
use laravel::http::{Next, Request, Response, StatusCode, middleware};

const ROOTS: [&str; 9] = [
    "/204",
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

use acloud_core::Cloud;
use acloud_core::plugins::noting_rights;
use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn settle_rights(request: Request, next: Next) -> laravel::Result<Response> {
    let (response, raised) = noting_rights(next.run(request)).await;
    if let Some(raise) = raised {
        let cloud = laravel::resolve::<Cloud>().await?;
        cloud.plugins.settle_rights(raise).await;
    }
    Ok(response)
}

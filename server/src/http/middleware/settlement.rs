use acloud_core::Cloud;
use laravel::http::{Method, Next, Request, Response, middleware};

const FILE_SYNC: &str = "/remote.php/";

#[middleware]
pub async fn settle_rights(request: Request, next: Next) -> laravel::Result<Response> {
    let changes = !request.path().starts_with(FILE_SYNC)
        && [Method::POST, Method::PUT, Method::PATCH, Method::DELETE]
            .iter()
            .any(|method| request.method() == method);
    let response = next.run(request).await;
    if changes {
        let cloud = laravel::resolve::<Cloud>().await?;
        settle(&cloud).await?;
    }

    Ok(response)
}

pub(crate) async fn settle(cloud: &Cloud) -> laravel::Result<()> {
    let settled = cloud
        .plugins
        .settle_rights()
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
    if settled.lapsed > 0 {
        tracing::warn!(
            lapsed = settled.lapsed,
            "nodes did not confirm the rights; their leases ran out"
        );
    }
    Ok(())
}

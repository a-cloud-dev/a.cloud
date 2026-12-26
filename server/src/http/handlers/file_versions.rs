use acloud_api::FileVersion;
use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_files::versions::{self, Of};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Json<Vec<FileVersion>>> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let versions = versions::list(&mut c, &ctx, Of::Node(id)).await?;
    let versions = versions
        .into_iter()
        .map(|version| FileVersion {
            id: version.id,
            size: version.size,
            modified_at: version.mtime,
        })
        .collect();

    Ok(Json(versions))
}

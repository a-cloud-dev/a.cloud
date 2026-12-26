use acloud_core::Cloud;
use acloud_files::versions;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, drive};

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    let mut tx = cloud.base.begin();
    versions::restore(&mut tx, &drive::person(&cloud, account.user.id), id).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}

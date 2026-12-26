use acloud_api::FileActivity;
use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_files::history;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Json<Vec<FileActivity>>> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let events = history::activity(&mut c, &ctx, id).await?;

    Ok(Json(
        events
            .into_iter()
            .map(|event| FileActivity {
                id: event.id,
                actor: event.actor,
                kind: event.kind,
                detail: event.detail,
                created_at: event.created_at,
            })
            .collect(),
    ))
}

use crate::support::Account;
use crate::support::by;
use acloud_api::{DeletedAccountView, DeletionPlanView};
use acloud_base::Error;
use acloud_core::Cloud;
use laravel::prelude::*;

use crate::http::{Failure, Result};
use crate::support::{retention, views};

pub fn deleted_view(
    account: &acloud_core::users::deletion::DeletedAccount,
    days: i64,
) -> DeletedAccountView {
    DeletedAccountView {
        id: account.user.id,
        username: account.user.username.clone(),
        display_name: account.user.display_name.clone(),
        deleted_at: account.deleted_at,
        purge_at: account
            .deleted_at
            .saturating_add(days.saturating_mul(86_400)),
        files: account.files,
        folders: account.folders,
        bytes: account.bytes,
        leaving: account.leaving.as_ref().map(views::leaving),
    }
}

pub async fn plan(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Json<DeletionPlanView>> {
    let plan = cloud.users.deletion_plan(id).await?;
    let retention_days = retention::deleted_account_days(&cloud).await?;

    Ok(Json(DeletionPlanView {
        files: plan.files,
        folders: plan.folders,
        bytes: plan.bytes,
        trashed_bytes: plan.trashed_bytes,
        version_bytes: plan.version_bytes,
        links: plan.links,
        shared_with_others: plan.shared_with_others,
        app_tokens: plan.app_tokens,
        retention_days,
    }))
}

pub async fn restore(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &request);
    cloud.users.restore(&operator.by(&cloud), id).await?;

    Ok(Redirect::back())
}

pub fn not_deleted(error: Error) -> Failure {
    match error {
        Error::Throttled => Failure::invalid("user", "account_not_deleted"),
        other => Failure::on_field(other, "targetId"),
    }
}

pub async fn purge(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &request);
    cloud.users.purge(&operator.by(&cloud), id).await?;

    Ok(Redirect::back())
}

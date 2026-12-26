use acloud_core::Cloud;
use acloud_people::groups::{GroupChange, save_groups};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::identity::login::Arrival;
use crate::support::{Account, by};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Members {
    user_ids: Vec<i64>,
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    input: ValidRequest<Members>,
) -> Result<Redirect> {
    let change = GroupChange {
        id: Some(id),
        name: None,
        members: Some(&input.user_ids),
    };
    let by = by(&cloud, account.user.id, Arrival::of(input.request()));
    let mut tx = cloud.base.begin();
    save_groups(&mut tx, &by, &[change]).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}

use crate::support::groups_of;
use acloud_api::ShareTargets;
use acloud_core::Cloud;
use acloud_people::groups::Which;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, views};

const LIMIT: usize = 20;

#[laravel::query]
pub struct Targets {
    #[default]
    q: String,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(targets): Query<Targets>,
    cloud: Inject<Cloud>,
) -> Result<Json<ShareTargets>> {
    let query = targets.q.trim().to_lowercase();
    let people = cloud
        .users
        .list(&query, i64::try_from(LIMIT).unwrap_or(20), 0)
        .await?
        .iter()
        .filter(|user| user.id != account.user.id && !user.is_disabled)
        .map(views::share_person)
        .collect();
    let groups = groups_of(&cloud, Which::All)
        .await?
        .iter()
        .filter(|group| group.name.to_lowercase().contains(&query))
        .take(LIMIT)
        .map(views::group)
        .collect();

    Ok(Json(ShareTargets { people, groups }))
}

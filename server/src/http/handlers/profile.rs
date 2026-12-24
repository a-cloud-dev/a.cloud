use acloud_api::ProfileView;
use acloud_core::Cloud;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let user = account.user.id;
    let profile = ProfileView {
        time_zone: cloud.profiles.time_zone(user).await?,
        avatar_version: cloud.profiles.avatar_version(user).await?,
        has_password: cloud.identity.links.has_password(user).await?,
        can_edit_identity: cloud.identity.links.list(user).await?.is_empty(),
    };

    Ok(inertia::render("account/Profile", props! { profile }))
}

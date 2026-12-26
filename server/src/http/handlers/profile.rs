use acloud_api::ProfileView;
use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::Account;
use crate::support::props::lazy_page;

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/Profile",
        lazy_page(
            &["profile"],
            profile_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn profile_data(cloud: Cloud, user: i64) -> Result<Value> {
    let profile = ProfileView {
        time_zone: cloud.profiles.time_zone(user).await?,
        avatar_version: cloud.profiles.avatar_version(user).await?,
        has_password: cloud.identity.links.has_password(user).await?,
        can_edit_identity: cloud.identity.links.list(user).await?.is_empty(),
    };

    Ok(json!({ "profile": profile }))
}

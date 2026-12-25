use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, notification_feed};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ReadRequest {
    #[validate(max_length(40).message("max_length::max"))]
    id: Option<String>,
    #[validate(max_length(64).message("max_length::max"))]
    app: Option<String>,
}

pub async fn read(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<ReadRequest>,
) -> Result<Redirect> {
    notification_feed::mark_read(
        &cloud,
        account.user.id,
        input.id.as_deref(),
        input.app.as_deref(),
    )
    .await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Preference {
    #[validate(required.message("required"), max_length(24).message("max_length::max"))]
    app: String,
    enabled: bool,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/Notifications",
        lazy_page(
            &["apps"],
            preference_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn preference_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let apps: Vec<acloud_api::NotificationPreference> = cloud
        .notifications
        .enabled_apps(user_id)
        .await?
        .into_iter()
        .map(|(app, enabled)| acloud_api::NotificationPreference { app, enabled })
        .collect();

    Ok(json!({ "apps": apps }))
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Preference>,
) -> Result<Redirect> {
    cloud
        .notifications
        .set_enabled(account.user.id, &input.app, input.enabled)
        .await?;

    Ok(Redirect::back())
}

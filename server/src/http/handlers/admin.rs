use acloud_api::SystemStats;
use acloud_core::Cloud;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;

pub async fn home(cloud: Inject<Cloud>) -> Result<Page> {
    let totals = cloud.users.totals().await?;
    let stats = SystemStats {
        users: totals.users,
        files: totals.files,
        stored_bytes: totals.stored_bytes,
        admins: totals.admins,
        groups: totals.groups,
        team_folders: totals.team_folders,
        sessions: totals.sessions,
        providers: totals.providers,
        events_today: totals.events_today,
        failures_today: totals.failures_today,
        version: env!("CARGO_PKG_VERSION").to_owned(),
    };

    Ok(inertia::render("admin/Home", props! { stats }))
}

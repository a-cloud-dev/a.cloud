use acloud_api::SystemStats;
use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;

pub async fn home(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Home",
        lazy_page(&["stats"], stats_data(Cloud::clone(&cloud))),
    ))
}

async fn stats_data(cloud: Cloud) -> Result<Value> {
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

    Ok(json!({ "stats": stats }))
}

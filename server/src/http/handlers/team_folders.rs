use crate::support::{Account, by, groups_of};
use acloud_api::{GroupView, StorageSummaryView, StorageUserView, TeamFolderView};
use acloud_core::Cloud;
use acloud_files::teams::Change;
use acloud_people::groups::Which;
use laravel::config::Section;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::config::CloudConfig;
use crate::http::{Failure, Result};
use crate::support::props::lazy_page;
use crate::support::views;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewTeamFolder {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(min_value(0))]
    quota_bytes: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct TeamFolderChanges {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(min_value(0))]
    quota_bytes: Option<i64>,
}

fn usage_view(found: &acloud_core::storage_summary::UserUsage) -> StorageUserView {
    StorageUserView {
        id: found.id,
        username: found.username.clone(),
        display_name: found.display_name.clone(),
        used: found.used,
        trashed: found.trashed,
        quota: found.quota,
    }
}

async fn storage_summary(cloud: &Cloud, data_dir: &std::path::Path) -> Result<StorageSummaryView> {
    let found = acloud_core::storage_summary::summary(&cloud.db).await?;
    let disk = acloud_core::health::disk_space(data_dir).ok();
    Ok(StorageSummaryView {
        used: found.used,
        trashed: found.trashed,
        disk_free: disk.and_then(|(free, _)| i64::try_from(free).ok()),
        disk_total: disk.and_then(|(_, total)| i64::try_from(total).ok()),
        top: found.top.iter().map(usage_view).collect(),
        near_quota: found.near_quota.iter().map(usage_view).collect(),
    })
}

pub async fn index(cloud: Inject<Cloud>, cloud_config: Section<CloudConfig>) -> Result<Page> {
    Ok(inertia::render(
        "admin/TeamFolders",
        lazy_page(
            &["folders", "groups", "summary"],
            folder_data(Cloud::clone(&cloud), cloud_config.data_dir.clone()),
        ),
    ))
}

async fn folder_data(cloud: Cloud, data_dir: std::path::PathBuf) -> Result<Value> {
    let found = cloud.teams.list().await?;
    let leaving = cloud.teams.leaving(&found).await?;
    let folders: Vec<TeamFolderView> = found
        .iter()
        .map(|folder| TeamFolderView {
            leaving: leaving.get(&folder.account_id).map(views::leaving),
            ..views::team_folder(folder)
        })
        .collect();
    let groups: Vec<GroupView> = groups_of(&cloud, Which::All)
        .await?
        .iter()
        .map(views::group)
        .collect();

    let summary = storage_summary(&cloud, &data_dir).await?;

    Ok(json!({ "folders": folders, "groups": groups, "summary": summary }))
}

pub async fn store(cloud: Inject<Cloud>, Valid(input): Valid<NewTeamFolder>) -> Result<Redirect> {
    cloud
        .teams
        .create(&input.name, input.quota_bytes)
        .await
        .map_err(|error| Failure::on_field(error, "name"))?;

    Ok(Redirect::back())
}

pub async fn update(
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<TeamFolderChanges>,
) -> Result<Redirect> {
    cloud
        .teams
        .update(id, Some(&input.name), input.quota_bytes)
        .await
        .map_err(|error| Failure::on_field(error, "name"))?;

    Ok(Redirect::back())
}

pub async fn destroy(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Redirect> {
    cloud.teams.change(id, Change::Deleted(true)).await?;

    Ok(Redirect::back())
}

pub async fn restore(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Redirect> {
    cloud
        .teams
        .change(id, Change::Deleted(false))
        .await
        .map_err(|error| Failure::on_field(error, "name"))?;

    Ok(Redirect::back())
}

pub async fn purge(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &request);
    cloud.teams.purge(&operator.by(&cloud), id).await?;

    Ok(Redirect::back())
}

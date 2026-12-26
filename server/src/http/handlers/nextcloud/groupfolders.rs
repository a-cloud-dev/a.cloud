use crate::support::groups_of;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::teams::TeamFolder;
use acloud_people::groups::Which;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::support::ocs::Ocs;
use crate::support::{Account, nextcloud::SPACE_UNLIMITED};

#[laravel::input]
#[validate(anyone)]
pub struct Mountpoint {
    #[validate(required)]
    mountpoint: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct GroupName {
    #[validate(required)]
    group: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Permissions {
    #[validate(required)]
    permissions: i32,
}

#[laravel::input]
#[validate(anyone)]
pub struct Quota {
    #[validate(required)]
    quota: i64,
}

pub fn format(folder: &TeamFolder) -> Value {
    let groups: Map<String, Value> = folder
        .groups
        .iter()
        .map(|group| (group.name.clone(), json!(group.permissions)))
        .collect();
    json!({
        "id": folder.id,
        "mount_point": folder.name,
        "quota": folder.quota_bytes.unwrap_or(SPACE_UNLIMITED),
        "acl": false,
        "acl_default_no_permission": false,
        "size": folder.used,
        "groups": groups,
        "manage": [],
        "managed_by": [],
    })
}

fn denied(ocs: Ocs, account: &Account) -> Option<Response> {
    (!account.user.is_admin).then(|| ocs.failure(403, "Administrator rights are required"))
}

fn failed(ocs: Ocs, error: Error) -> laravel::Result<Response> {
    match error {
        Error::NotFound => Ok(ocs.failure(404, "Folder not found")),
        Error::AlreadyExists(_) => Ok(ocs.failure(409, "Mount point already exists")),
        Error::Invalid { reason, .. } => Ok(ocs.failure(400, &reason)),
        other => Err(other.into()),
    }
}

async fn group_id(cloud: &Cloud, name: &str) -> Result<i64, Error> {
    groups_of(cloud, Which::All)
        .await?
        .into_iter()
        .find(|group| group.name.eq_ignore_ascii_case(name))
        .map(|group| group.id)
        .ok_or(Error::NotFound)
}

pub async fn index(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    let folders: Map<String, Value> = cloud
        .teams
        .list()
        .await?
        .iter()
        .filter(|folder| folder.deleted_at.is_none())
        .map(|folder| (folder.id.to_string(), format(folder)))
        .collect();

    Ok(ocs.ok(folders))
}

pub async fn show(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    match cloud.teams.find(id).await {
        Ok(folder) if folder.deleted_at.is_none() => Ok(ocs.ok(format(&folder))),
        Ok(_) => Ok(ocs.failure(404, "Folder not found")),
        Err(error) => failed(ocs, error),
    }
}

pub async fn store(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Mountpoint>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    match cloud.teams.create(&input.mountpoint, None).await {
        Ok(folder) => Ok(ocs.ok(format(&folder))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn destroy(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    match cloud.teams.delete(id).await {
        Ok(()) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn rename(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Mountpoint>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    match cloud.teams.rename(id, &input.mountpoint).await {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn quota(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Quota>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    let bytes = (input.quota >= 0).then_some(input.quota);
    match cloud.teams.set_quota(id, bytes).await {
        Ok(folder) => Ok(ocs.ok(json!({"success": true, "folder": format(&folder)}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn add_group(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<GroupName>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    let result = match group_id(&cloud, &input.group).await {
        Ok(group) => {
            cloud
                .teams
                .set_group(id, group, acloud_core::teams::EDITOR)
                .await
        }
        Err(error) => Err(error),
    };
    match result {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn set_permissions(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params((id, group)): Params<(i64, String)>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Permissions>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    let result = match group_id(&cloud, &group).await {
        Ok(found) => cloud.teams.set_group(id, found, input.permissions).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn remove_group(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params((id, group)): Params<(i64, String)>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &account) {
        return Ok(response);
    }
    let result = match group_id(&cloud, &group).await {
        Ok(found) => cloud.teams.remove_group(id, found).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

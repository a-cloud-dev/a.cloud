use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::teams::{Change, TeamFolder};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::guard::Client;
use crate::ocs::Ocs;
use crate::version::SPACE_UNLIMITED;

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
        .map(|group| (group.name.clone(), json!(group.permissions.bits())))
        .collect();
    json!({
        "id": folder.id,
        "mount_point": folder.name,
        "quota": folder.usage.quota.unwrap_or(SPACE_UNLIMITED),
        "acl": false,
        "acl_default_no_permission": false,
        "size": folder.usage.used,
        "groups": groups,
        "manage": [],
        "managed_by": [],
    })
}

fn denied(ocs: Ocs, client: &Client) -> Option<Response> {
    (!client.user.is_admin).then(|| ocs.failure(403, "Administrator rights are required"))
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
    cloud
        .groups
        .list()
        .await?
        .into_iter()
        .find(|group| group.name.eq_ignore_ascii_case(name))
        .map(|group| group.id)
        .ok_or(Error::NotFound)
}

pub async fn index(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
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
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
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
    Authenticated(client): Authenticated<Client>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Mountpoint>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    match cloud.teams.create(&input.mountpoint, None).await {
        Ok(folder) => Ok(ocs.ok(format(&folder))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn destroy(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    match cloud.teams.change(id, Change::Deleted(true)).await {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn rename(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Mountpoint>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    match cloud
        .teams
        .change(id, Change::Name(&input.mountpoint))
        .await
    {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn quota(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Quota>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    let bytes = (input.quota >= 0).then_some(input.quota);
    match cloud.teams.update(id, None, bytes).await {
        Ok(folder) => Ok(ocs.ok(json!({"success": true, "folder": format(&folder)}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn add_group(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<GroupName>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    let result = match group_id(&cloud, &input.group).await {
        Ok(group) => {
            let change = Change::Group(group, Some(acloud_files::Permissions::EDITOR));
            cloud.teams.change(id, change).await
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
    Authenticated(client): Authenticated<Client>,
    Params((id, group)): Params<(i64, String)>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Permissions>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    let permissions = acloud_files::Permissions::from_bits(input.permissions);
    if permissions.bits() != input.permissions {
        return Ok(ocs.failure(400, "unknown permissions"));
    }
    let result = match group_id(&cloud, &group).await {
        Ok(found) => {
            let change = Change::Group(found, Some(permissions));
            cloud.teams.change(id, change).await
        }
        Err(error) => Err(error),
    };
    match result {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

pub async fn remove_group(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params((id, group)): Params<(i64, String)>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if let Some(response) = denied(ocs, &client) {
        return Ok(response);
    }
    let result = match group_id(&cloud, &group).await {
        Ok(found) => cloud.teams.change(id, Change::Group(found, None)).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(_) => Ok(ocs.ok(json!({"success": true}))),
        Err(error) => failed(ocs, error),
    }
}

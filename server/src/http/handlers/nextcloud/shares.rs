use std::collections::HashMap;

use crate::support::groups_of;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::iam::Resource;
use acloud_core::iam::catalogue::SHARE_FEDERATED;
use acloud_files::shares::{Change, Changes, Grantee, Of, Share, SharedWith, Terms};
use acloud_files::{Crumb, Entry, Permissions, Which, find, paths};
use acloud_nextcloud::{Client, Ocs};
use acloud_people::groups::Which as Groups;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::{Value, json};

use crate::support::{dates, drive, sharing, thumbnails};

const USER_SHARE: i64 = 0;
const GROUP_SHARE: i64 = 1;
const LINK_SHARE: i64 = 3;
const REMOTE_SHARE: i64 = 6;
const REMOTE_GROUP_SHARE: i64 = 9;
const READ_ONLY: i32 = 1;
const EVERYTHING: i32 = 31;
const HIDDEN_PASSWORD: &str = "1";
const WRONG_DATE: &str = "Invalid date. Format must be YYYY-MM-DD";

#[laravel::query]
#[serde(rename_all = "snake_case")]
pub struct Listing {
    path: Option<String>,
    shared_with_me: Option<bool>,
}

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase")]
pub struct NewShare {
    #[validate(required.message("required"))]
    path: String,
    #[validate(required.message("required"))]
    share_type: i64,
    share_with: Option<String>,
    permissions: Option<i32>,
    password: Option<Password>,
    expire_date: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase")]
pub struct ShareChanges {
    permissions: Option<i32>,
    password: Sometimes<Option<Password>>,
    expire_date: Sometimes<Option<String>>,
}

pub async fn index(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if listing.shared_with_me == Some(true) {
        return Ok(ocs.ok(Vec::<Value>::new()));
    }
    let user_id = client.user.id;
    let shares = match listing.path.as_deref() {
        Some(path) => match drive::at_path(&cloud, user_id, &segments(path)).await {
            Ok(entry) => sharing::listed(&cloud, user_id, Of::Nodes(&[entry.node.id])).await?,
            Err(Error::NotFound) => {
                return Ok(ocs.failure(404, "Wrong path, file/folder does not exist"));
            }
            Err(error) => return Err(error.into()),
        },
        None => sharing::listed(&cloud, user_id, Of::Given).await?,
    };

    Ok(ocs.ok(format_shares(&cloud, user_id, &shares).await?))
}

pub async fn show(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    match sharing::found(&cloud, client.user.id, id).await {
        Ok(share) => Ok(ocs.ok(format_shares(&cloud, client.user.id, &[share]).await?)),
        Err(Error::NotFound) => Ok(ocs.failure(404, "Wrong share ID, share does not exist")),
        Err(error) => Err(error.into()),
    }
}

pub async fn store(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewShare>,
) -> laravel::Result<Response> {
    let user_id = client.user.id;
    let entry = match drive::at_path(&cloud, user_id, &segments(&input.path)).await {
        Ok(entry) => entry,
        Err(Error::NotFound) => {
            return Ok(ocs.failure(404, "Wrong path, file/folder does not exist"));
        }
        Err(error) => return Err(error.into()),
    };
    if matches!(input.share_type, REMOTE_SHARE | REMOTE_GROUP_SHARE) {
        let allowed = cloud
            .iam
            .require(user_id, SHARE_FEDERATED, Resource::SYSTEM)
            .await;
        match allowed {
            Err(Error::Forbidden) => {
                return Ok(ocs.failure(403, "Federated sharing is turned off"));
            }
            Err(error) => return Err(error.into()),
            Ok(()) => {}
        }
    }
    let grantee = match grantee(&cloud, &input).await? {
        Ok(grantee) => grantee,
        Err(message) => return Ok(ocs.failure(404, message)),
    };
    let Ok(expires_at) = asked_date(input.expire_date.as_deref()) else {
        return Ok(ocs.failure(404, WRONG_DATE));
    };
    let default_bits = if input.share_type == LINK_SHARE {
        READ_ONLY
    } else {
        EVERYTHING
    };
    let terms = Terms {
        permissions: Permissions::from_bits(input.permissions.unwrap_or(default_bits)),
        expires_at,
        password: input.password.as_ref().map(Password::as_str),
    };
    match sharing::given(&cloud, user_id, entry.node.id, grantee, &terms).await {
        Ok(share) => Ok(ocs.ok(format_share(&cloud, user_id, &share).await?)),
        Err(Error::Forbidden) => Ok(ocs.failure(403, "You are not allowed to share this item")),
        Err(Error::AlreadyExists(_)) => {
            Ok(ocs.failure(403, "Sharing is already enabled for this recipient"))
        }
        Err(Error::Invalid { reason, .. }) => Ok(ocs.failure(400, &reason)),
        Err(error) => Err(error.into()),
    }
}

pub async fn update(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(changes): Valid<ShareChanges>,
) -> laravel::Result<Response> {
    let user_id = client.user.id;
    let password = match &changes.password {
        Sometimes::Missing => Change::Keep,
        Sometimes::Present(None) => Change::Clear,
        Sometimes::Present(Some(sent)) if sent.as_str().is_empty() => Change::Clear,
        Sometimes::Present(Some(sent)) if sent.as_str() == HIDDEN_PASSWORD => {
            match has_password(&cloud, user_id, id).await {
                Ok(true) => Change::Keep,
                Ok(false) | Err(Error::NotFound) => Change::Set(sent.as_str()),
                Err(error) => return Err(error.into()),
            }
        }
        Sometimes::Present(Some(sent)) => Change::Set(sent.as_str()),
    };
    let expires_at = match &changes.expire_date {
        Sometimes::Missing => Change::Keep,
        Sometimes::Present(text) => match asked_date(text.as_deref()) {
            Ok(date) => date.map_or(Change::Clear, Change::Set),
            Err(WrongDate) => return Ok(ocs.failure(400, WRONG_DATE)),
        },
    };
    let changes = Changes {
        permissions: changes.permissions.map(Permissions::from_bits),
        expires_at,
        password,
    };
    match sharing::changed(&cloud, user_id, id, &changes).await {
        Err(Error::NotFound) => Ok(ocs.failure(404, "Wrong share ID, share does not exist")),
        Ok(share) => Ok(ocs.ok(format_share(&cloud, user_id, &share).await?)),
        Err(Error::Invalid { reason, .. }) => Ok(ocs.failure(400, &reason)),
        Err(error) => Err(error.into()),
    }
}

pub async fn destroy(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    match sharing::ended(&cloud, client.user.id, id).await {
        Ok(()) => Ok(ocs.ok(Vec::<Value>::new())),
        Err(Error::NotFound) => Ok(ocs.failure(404, "Wrong share ID, share does not exist")),
        Err(error) => Err(error.into()),
    }
}

async fn has_password(cloud: &Cloud, user_id: i64, id: i64) -> acloud_base::Result<bool> {
    let share = sharing::found(cloud, user_id, id).await?;
    Ok(matches!(
        share.with,
        SharedWith::Link {
            has_password: true,
            ..
        }
    ))
}

struct WrongDate;

fn asked_date(text: Option<&str>) -> Result<Option<i64>, WrongDate> {
    match text.map(|text| text.trim_matches('"')) {
        None | Some("") => Ok(None),
        Some(text) => dates::parse_date(text).map(Some).ok_or(WrongDate),
    }
}

async fn grantee(
    cloud: &Cloud,
    input: &NewShare,
) -> laravel::Result<Result<Grantee, &'static str>> {
    let target = input.share_with.as_deref().unwrap_or_default();
    Ok(match input.share_type {
        USER_SHARE => match cloud.users.find_by_username(target).await {
            Ok(user) => Ok(Grantee::Person(user.id)),
            Err(Error::NotFound) => Err("Sharee does not exist"),
            Err(error) => return Err(error.into()),
        },
        GROUP_SHARE => groups_of(cloud, Groups::All)
            .await?
            .iter()
            .find(|group| group.name.eq_ignore_ascii_case(target))
            .map(|group| Grantee::Group(group.id))
            .ok_or("Sharee does not exist"),
        LINK_SHARE => Ok(Grantee::Link),
        _ => Err("Unknown share type"),
    })
}

fn segments(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

async fn format_share(cloud: &Cloud, user_id: i64, share: &Share) -> laravel::Result<Value> {
    let mut formatted = format_shares(cloud, user_id, std::slice::from_ref(share)).await?;

    Ok(formatted.remove(0))
}

async fn format_shares(
    cloud: &Cloud,
    user_id: i64,
    shares: &[Share],
) -> laravel::Result<Vec<Value>> {
    let mut nodes: Vec<i64> = shares.iter().map(|share| share.node_id).collect();
    nodes.sort_unstable();
    nodes.dedup();
    let mut c = cloud.base.connection().await?;
    let ctx = drive::person(cloud, user_id);
    let entries = find(&mut c, &ctx, Which::Ids(&nodes)).await?;
    let trails = paths(&mut c, &ctx, &nodes).await?;
    let known: HashMap<i64, Entry> = entries
        .into_iter()
        .map(|entry| (entry.node.id, entry))
        .collect();

    shares
        .iter()
        .map(|share| {
            let entry = known.get(&share.node_id).ok_or(Error::NotFound)?;
            let trail = trails.get(&share.node_id).map_or(&[][..], Vec::as_slice);
            Ok(described(share, entry, trail))
        })
        .collect()
}

fn described(share: &Share, entry: &Entry, trail: &[Crumb]) -> Value {
    let names: Vec<&str> = trail.iter().skip(1).map(|crumb| &*crumb.name).collect();
    let path = format!("/{}", names.join("/"));
    let owner = &share.sharer;
    let node = &entry.node;
    let mut data = json!({
        "id": share.id.to_string(),
        "uid_owner": owner.username,
        "displayname_owner": owner.name,
        "permissions": share.permissions.bits(),
        "can_edit": true,
        "can_delete": true,
        "stime": share.created_at,
        "parent": null,
        "expiration": share.expires_at.map(dates::format_date),
        "token": null,
        "uid_file_owner": entry.owner.username,
        "note": "",
        "label": "",
        "displayname_file_owner": entry.owner.name,
        "path": path,
        "item_type": if node.is_dir { "folder" } else { "file" },
        "item_permissions": entry.permissions.bits(),
        "mimetype": node.mime,
        "has_preview": node.content().is_ok() && thumbnails::can_thumbnail(&node.mime, node.size),
        "storage_id": format!("home::{}", entry.owner.username),
        "storage": 1,
        "item_source": node.id,
        "file_source": node.id,
        "file_parent": node.parent_id,
        "file_target": format!("/{}", entry.name),
        "item_size": node.size,
        "item_mtime": node.mtime,
        "hide_download": 0,
        "mail_send": 0,
    });
    let extra = grantee_fields(&share.with);
    if let (Value::Object(base), Value::Object(more)) = (&mut data, extra) {
        base.extend(more);
    }
    data
}

fn grantee_fields(with: &SharedWith) -> Value {
    match with {
        SharedWith::Person { person, email } => json!({
            "share_type": USER_SHARE,
            "share_with": person.username,
            "share_with_displayname": person.name,
            "share_with_displayname_unique": email.as_ref().unwrap_or(&person.username),
        }),
        SharedWith::Group { name, .. } => json!({
            "share_type": GROUP_SHARE,
            "share_with": name,
            "share_with_displayname": name,
        }),
        SharedWith::Link {
            token,
            has_password,
        } => json!({
            "share_type": LINK_SHARE,
            "token": token,
            "url": format!("{}/s/{token}", laravel::config().app.url),
            "share_with": if *has_password { Value::String(HIDDEN_PASSWORD.to_owned()) } else { Value::Null },
            "password": if *has_password { Value::String(HIDDEN_PASSWORD.to_owned()) } else { Value::Null },
            "share_with_displayname": "(Shared link)",
            "send_password_by_talk": false,
        }),
    }
}

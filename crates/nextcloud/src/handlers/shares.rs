mod answer;
mod dates;
mod refusal;

use acloud_base::{Ctx, Error, only};
use acloud_core::Cloud;
use acloud_core::iam::Resource;
use acloud_core::iam::catalogue::SHARE_FEDERATED;
use acloud_files::shares::{
    Change, Changes, Grantee, Of, Share, SharedWith, Terms, change, list, share, unshare,
};
use acloud_files::{Entry, Permissions, Which, find};
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::Value;

use self::answer::Teller;
use super::segments;
use crate::guard::Client;
use crate::ocs::Ocs;
use crate::previews::Previews;

const USER_SHARE: i64 = 0;
const GROUP_SHARE: i64 = 1;
const LINK_SHARE: i64 = 3;
const REMOTE_SHARE: i64 = 6;
const REMOTE_GROUP_SHARE: i64 = 9;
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
    previews: Inject<dyn Previews>,
) -> laravel::Result<Response> {
    let user_id = client.user.id;
    let entry = match listing.path.as_deref() {
        Some(path) => match at_path(&cloud, user_id, path).await {
            Ok(entry) => Some(entry),
            Err(Error::NotFound) => {
                return Ok(ocs.failure(404, "Wrong path, file/folder does not exist"));
            }
            Err(error) => return Err(error.into()),
        },
        None => None,
    };
    let node = entry.map(|entry| entry.node.id);
    let shares = if listing.shared_with_me == Some(true) {
        let mut received = listed(&cloud, user_id, Of::Received).await?;
        received.retain(|share| node.is_none_or(|node| node == share.node_id));
        received
    } else if let Some(node) = node {
        listed(&cloud, user_id, Of::Nodes(&[node])).await?
    } else {
        listed(&cloud, user_id, Of::Given).await?
    };

    Ok(ocs.ok(Teller::new(&cloud, &*previews, user_id)
        .all(&shares)
        .await?))
}

pub async fn show(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    previews: Inject<dyn Previews>,
) -> laravel::Result<Response> {
    match found(&cloud, client.user.id, id).await {
        Ok(share) => Ok(ocs.ok(Teller::new(&cloud, &*previews, client.user.id)
            .all(&[share])
            .await?)),
        Err(Error::NotFound) => Ok(ocs.failure(404, "Wrong share ID, share does not exist")),
        Err(error) => Err(error.into()),
    }
}

pub async fn store(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    cloud: Inject<Cloud>,
    previews: Inject<dyn Previews>,
    Valid(input): Valid<NewShare>,
) -> laravel::Result<Response> {
    let user_id = client.user.id;
    let entry = match at_path(&cloud, user_id, &input.path).await {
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
    let default = if grantee == Grantee::Link {
        Permissions::READ
    } else {
        entry.permissions
    };
    let terms = Terms {
        permissions: input.permissions.map_or(default, Permissions::from_bits),
        expires_at,
        password: input.password.as_ref().map(Password::as_str),
    };
    match given(&cloud, user_id, entry.node.id, grantee, &terms).await {
        Ok(share) => Ok(ocs.ok(Teller::new(&cloud, &*previews, user_id).one(&share).await?)),
        Err(Error::Forbidden) => {
            let is_link = grantee == Grantee::Link;
            let reason = refusal::reason(&cloud, user_id, entry.node.id, is_link).await?;
            Ok(ocs.failure(403, reason))
        }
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
    previews: Inject<dyn Previews>,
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
    match changed(&cloud, user_id, id, &changes).await {
        Err(Error::NotFound) => Ok(ocs.failure(404, "Wrong share ID, share does not exist")),
        Err(Error::Forbidden) => {
            let share = found(&cloud, user_id, id).await?;
            let is_link = matches!(share.with, SharedWith::Link { .. });
            let reason = refusal::reason(&cloud, user_id, share.node_id, is_link).await?;
            Ok(ocs.failure(403, reason))
        }
        Ok(share) => Ok(ocs.ok(Teller::new(&cloud, &*previews, user_id).one(&share).await?)),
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
    match ended(&cloud, client.user.id, id).await {
        Ok(()) => Ok(ocs.ok(Vec::<Value>::new())),
        Err(Error::NotFound) => Ok(ocs.failure(404, "Wrong share ID, share does not exist")),
        Err(error) => Err(error.into()),
    }
}

async fn has_password(cloud: &Cloud, user_id: i64, id: i64) -> acloud_base::Result<bool> {
    let share = found(cloud, user_id, id).await?;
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
        Some(text) => dates::parse(text).map(Some).ok_or(WrongDate),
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
        GROUP_SHARE => cloud
            .all_groups()
            .await?
            .iter()
            .find(|group| group.name.eq_ignore_ascii_case(target))
            .map(|group| Grantee::Group(group.id))
            .ok_or("Sharee does not exist"),
        LINK_SHARE => Ok(Grantee::Link),
        _ => Err("Unknown share type"),
    })
}

async fn at_path(cloud: &Cloud, user_id: i64, path: &str) -> acloud_base::Result<Entry> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(user_id, &cloud.iam);
    only(find(&mut c, &ctx, Which::Path(&segments(path))).await?)
}

async fn listed(cloud: &Cloud, user_id: i64, of: Of<'_>) -> acloud_base::Result<Vec<Share>> {
    let mut c = cloud.base.connection().await?;
    list(&mut c, &Ctx::person(user_id, &cloud.iam), of).await
}

async fn found(cloud: &Cloud, user_id: i64, id: i64) -> acloud_base::Result<Share> {
    only(listed(cloud, user_id, Of::Ids(&[id])).await?)
}

async fn given(
    cloud: &Cloud,
    user_id: i64,
    node: i64,
    with: Grantee,
    terms: &Terms<'_>,
) -> acloud_base::Result<Share> {
    let mut tx = cloud.base.begin();
    let ctx = Ctx::person(user_id, &cloud.iam);
    let made = only(share(&mut tx, &ctx, &[node], &[with], terms).await?)?;
    tx.commit().await?;
    Ok(made)
}

async fn changed(
    cloud: &Cloud,
    user_id: i64,
    id: i64,
    changes: &Changes<'_>,
) -> acloud_base::Result<Share> {
    let mut tx = cloud.base.begin();
    let ctx = Ctx::person(user_id, &cloud.iam);
    let share = only(change(&mut tx, &ctx, &[id], changes).await?)?;
    tx.commit().await?;
    Ok(share)
}

async fn ended(cloud: &Cloud, user_id: i64, id: i64) -> acloud_base::Result<()> {
    let mut tx = cloud.base.begin();
    unshare(&mut tx, &Ctx::person(user_id, &cloud.iam), &[id]).await?;
    tx.commit().await
}

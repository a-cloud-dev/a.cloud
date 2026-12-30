use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::users::User;
use acloud_files::{Usage, usage};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::guard::Client;
use crate::ocs::Ocs;
use crate::version::{SPACE_UNKNOWN, SPACE_UNLIMITED};

pub async fn show(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    Ok(ocs.ok(user_data(&cloud, &client.user).await?))
}

pub async fn lookup(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(login): Params<String>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    let is_self = client.user.username.eq_ignore_ascii_case(&login);
    if !is_self && !client.user.is_admin {
        return Ok(ocs.failure(404, "User does not exist"));
    }
    let Ok(user) = cloud.users.find_by_username(&login).await else {
        return Ok(ocs.failure(404, "User does not exist"));
    };

    Ok(ocs.ok(user_data(&cloud, &user).await?))
}

async fn usage_of(cloud: &Cloud, person: i64) -> acloud_base::Result<Usage> {
    let mut c = cloud.base.connection().await?;
    let mut used = usage(&mut c, &[person]).await?;
    used.remove(&person).ok_or(Error::NotFound)
}

async fn user_data(cloud: &Cloud, user: &User) -> laravel::Result<Value> {
    let usage = usage_of(cloud, user.id).await?;
    let quota = match usage.quota {
        Some(total) => json!({
            "free": (total - usage.used).max(0),
            "used": usage.used,
            "total": total,
            "relative": if total > 0 { (usage.used as f64 / total as f64 * 10_000.0).round() / 100.0 } else { 0.0 },
            "quota": total,
        }),
        None => json!({
            "free": SPACE_UNKNOWN,
            "used": usage.used,
            "total": SPACE_UNKNOWN,
            "relative": 0,
            "quota": SPACE_UNLIMITED,
        }),
    };

    Ok(json!({
        "enabled": !user.is_disabled,
        "storageLocation": "",
        "id": user.username,
        "lastLogin": 0,
        "backend": "Database",
        "subadmin": [],
        "quota": quota,
        "manager": "",
        "email": user.email,
        "displayname": user.display_name,
        "display-name": user.display_name,
        "phone": "",
        "address": "",
        "website": "",
        "twitter": "",
        "organisation": user.department,
        "role": user.title,
        "headline": "",
        "groups": [],
        "language": "en",
        "locale": "",
        "notify_email": null,
        "backendCapabilities": {"setDisplayName": false, "setPassword": false},
    }))
}

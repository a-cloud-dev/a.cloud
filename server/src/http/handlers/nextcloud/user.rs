use acloud_core::Cloud;
use acloud_core::users::User;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::support::nextcloud::{SPACE_UNKNOWN, SPACE_UNLIMITED};
use crate::support::ocs::Ocs;
use crate::support::{Account, drive};

pub async fn show(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    Ok(ocs.ok(user_data(&cloud, &account.user).await?))
}

pub async fn lookup(
    ocs: Ocs,
    Authenticated(account): Authenticated<Account>,
    Params(login): Params<String>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    let is_self = account.user.username.eq_ignore_ascii_case(&login);
    if !is_self && !account.user.is_admin {
        return Ok(ocs.failure(404, "User does not exist"));
    }
    let Ok(user) = cloud.users.find_by_username(&login).await else {
        return Ok(ocs.failure(404, "User does not exist"));
    };

    Ok(ocs.ok(user_data(&cloud, &user).await?))
}

async fn user_data(cloud: &Cloud, user: &User) -> laravel::Result<Value> {
    let usage = drive::usage_of(cloud, user.id).await?;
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
        "groups": [],
        "language": "en",
        "locale": "",
        "notify_email": null,
        "backendCapabilities": {"setDisplayName": false, "setPassword": false},
    }))
}

use acloud_core::Cloud;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::guard::Client;
use crate::ocs::Ocs;

const PER_PAGE: i64 = 200;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Search {
    #[default]
    search: String,
    per_page: Option<u32>,
}

pub async fn index(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Query(search): Query<Search>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    let needle = search.search.trim().to_lowercase();
    let limit = search
        .per_page
        .map_or(PER_PAGE, i64::from)
        .clamp(1, PER_PAGE);
    let (mut exact_users, mut users) = (Vec::new(), Vec::new());
    for user in cloud.users.list(&needle, limit, 0).await?.iter() {
        if user.id == client.user.id || user.is_disabled {
            continue;
        }
        let entry = json!({
            "label": user.display_name,
            "uuid": user.username,
            "name": user.display_name,
            "value": {"shareType": 0, "shareWith": user.username},
        });
        if user.username.to_lowercase() == needle {
            exact_users.push(entry);
        } else {
            users.push(entry);
        }
    }
    let (mut exact_groups, mut groups) = (Vec::new(), Vec::new());
    for group in cloud
        .groups
        .list()
        .await?
        .iter()
        .filter(|group| group.name.to_lowercase().contains(&needle))
    {
        let entry =
            json!({"label": group.name, "value": {"shareType": 1, "shareWith": group.name}});
        if group.name.to_lowercase() == needle {
            exact_groups.push(entry);
        } else {
            groups.push(entry);
        }
    }
    let empty: Vec<Value> = Vec::new();

    Ok(ocs.ok(json!({
        "exact": {
            "users": exact_users, "groups": exact_groups, "remotes": empty, "remote_groups": empty,
            "emails": empty, "circles": empty, "rooms": empty,
        },
        "users": users,
        "groups": groups,
        "remotes": empty,
        "remote_groups": empty,
        "emails": empty,
        "circles": empty,
        "rooms": empty,
        "lookup": empty,
        "lookupEnabled": false,
    })))
}

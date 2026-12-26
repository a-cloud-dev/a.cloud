use crate::support::groups_of;
use acloud_core::Cloud;
use acloud_people::groups::Which;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::support::Account;
use crate::support::ocs::Ocs;

const USER_TYPE: i64 = 0;
const GROUP_TYPE: i64 = 1;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Search {
    #[default]
    search: String,
    limit: Option<u32>,
    share_types: Option<Vec<i64>>,
}

pub async fn show(
    ocs: Ocs,
    Authenticated(_account): Authenticated<Account>,
    Query(search): Query<Search>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    let limit = i64::from(search.limit.unwrap_or(10).clamp(1, 100));
    let needle = search.search.trim().to_lowercase();
    let wanted = search
        .share_types
        .unwrap_or_else(|| vec![USER_TYPE, GROUP_TYPE]);
    let mut found: Vec<Value> = Vec::new();
    if wanted.contains(&USER_TYPE) {
        for user in cloud
            .users
            .list(&needle, limit, 0)
            .await?
            .iter()
            .filter(|user| !user.is_disabled)
        {
            found.push(json!({
                "id": user.username,
                "label": user.display_name,
                "icon": "icon-user",
                "source": "users",
                "status": "",
                "subline": "",
                "shareWithDisplayNameUnique": user.confirmed_email().unwrap_or(&user.username).to_owned(),
            }));
        }
    }
    if wanted.contains(&GROUP_TYPE) {
        for group in groups_of(&cloud, Which::All)
            .await?
            .iter()
            .filter(|group| group.name.to_lowercase().contains(&needle))
        {
            found.push(json!({
                "id": group.name,
                "label": group.name,
                "icon": "icon-contacts-dark",
                "source": "groups",
                "status": "",
                "subline": "",
                "shareWithDisplayNameUnique": group.name,
            }));
        }
    }
    found.truncate(usize::try_from(limit).unwrap_or(10));

    Ok(ocs.ok(found))
}

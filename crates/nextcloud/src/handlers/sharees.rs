use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::users::User;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::guard::Client;
use crate::ocs::Ocs;

const PER_PAGE: u32 = 200;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Search {
    #[default]
    search: String,
    page: Option<u32>,
    per_page: Option<u32>,
}

struct Page {
    needle: String,
    limit: u32,
    offset: u32,
}

#[derive(Default)]
struct Found {
    exact: Vec<Value>,
    others: Vec<Value>,
}

impl Search {
    fn page(&self) -> Option<Page> {
        let limit = self.per_page.unwrap_or(PER_PAGE).min(PER_PAGE);
        let before = self.page.unwrap_or(1).checked_sub(1)?;
        (limit > 0).then(|| Page {
            needle: self.search.trim().to_lowercase(),
            limit,
            offset: before.saturating_mul(limit),
        })
    }
}

fn person(user: &User) -> Value {
    json!({
        "label": user.display_name,
        "uuid": user.username,
        "name": user.display_name,
        "value": {"shareType": 0, "shareWith": user.username},
    })
}

async fn people(cloud: &Cloud, me: i64, page: &Page) -> acloud_base::Result<Found> {
    let may_be_named = |user: &User| user.id != me && !user.is_disabled;
    let typed = match cloud.users.find_by_username(&page.needle).await {
        Ok(user) => Some(user).filter(may_be_named),
        Err(Error::NotFound) => None,
        Err(error) => return Err(error),
    };
    let listed = cloud
        .users
        .list(&page.needle, page.limit.into(), page.offset.into())
        .await?;
    let typed_id = typed.as_ref().map(|user| user.id);
    Ok(Found {
        exact: typed
            .iter()
            .filter(|_| page.offset == 0)
            .map(person)
            .collect(),
        others: listed
            .iter()
            .filter(|user| may_be_named(user) && Some(user.id) != typed_id)
            .map(person)
            .collect(),
    })
}

async fn groups(cloud: &Cloud, page: &Page) -> acloud_base::Result<Found> {
    let mut found = Found::default();
    let mut passed = 0;
    for group in &cloud.all_groups().await? {
        let name = group.name.to_lowercase();
        if !name.contains(&page.needle) {
            continue;
        }
        let entry =
            json!({"label": group.name, "value": {"shareType": 1, "shareWith": group.name}});
        if name == page.needle {
            if page.offset == 0 {
                found.exact.push(entry);
            }
            continue;
        }
        if (page.offset..page.offset.saturating_add(page.limit)).contains(&passed) {
            found.others.push(entry);
        }
        passed += 1;
    }
    Ok(found)
}

pub async fn index(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Query(search): Query<Search>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    let Some(page) = search.page() else {
        return Ok(ocs.failure(400, "Invalid page"));
    };
    let people = people(&cloud, client.user.id, &page).await?;
    let groups = groups(&cloud, &page).await?;
    let empty: Vec<Value> = Vec::new();

    Ok(ocs.ok(json!({
        "exact": {
            "users": people.exact, "groups": groups.exact, "remotes": empty, "remote_groups": empty,
            "emails": empty, "circles": empty, "rooms": empty,
        },
        "users": people.others,
        "groups": groups.others,
        "remotes": empty,
        "remote_groups": empty,
        "emails": empty,
        "circles": empty,
        "rooms": empty,
        "lookup": empty,
        "lookupEnabled": false,
    })))
}

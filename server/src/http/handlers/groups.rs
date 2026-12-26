use acloud_api::{GroupRuleRef, GroupUsageView, GroupView, Person};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::iam::{By, Client, Principal};
use acloud_core::users::UserFilter;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::{Failure, Result};
use crate::support::props::lazy_page;
use crate::support::{Account, by, views};

const CANDIDATES: i64 = 1000;

async fn usage_of(cloud: &Cloud, by: &By<'_>, group: i64) -> Result<GroupUsageView> {
    let team_folders = cloud
        .teams
        .list()
        .await?
        .iter()
        .filter(|folder| folder.deleted_at.is_none())
        .map(views::team_folder)
        .filter(|folder| folder.groups.iter().any(|entry| entry.group_id == group))
        .map(|folder| folder.name)
        .collect();
    let rules = cloud
        .iam
        .list_rules(by)
        .await?
        .into_iter()
        .filter(|rule| rule.principal == Some(Principal::Group(group)))
        .map(|rule| GroupRuleRef {
            id: rule.id,
            name: rule.name,
            effect: rule.effect.as_str().to_owned(),
            enabled: rule.enabled,
        })
        .collect();

    Ok(GroupUsageView {
        team_folders,
        rules,
    })
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewGroup {
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    name: String,
}

pub async fn index(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Groups",
        lazy_page(&["groups"], group_list(Cloud::clone(&cloud))),
    ))
}

async fn group_list(cloud: Cloud) -> Result<Value> {
    let groups: Vec<GroupView> = cloud
        .groups
        .list()
        .await?
        .iter()
        .map(views::group)
        .collect();

    Ok(json!({ "groups": groups }))
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Page> {
    let client = by::client(&request);
    let found = cloud
        .groups
        .list()
        .await?
        .into_iter()
        .find(|group| group.id == id)
        .ok_or(Error::NotFound)?;
    Ok(inertia::render(
        "admin/Group",
        lazy_page(
            &["group", "members", "candidates", "usage"],
            group_data(Cloud::clone(&cloud), account.user.id, client, found),
        ),
    ))
}

async fn group_data(
    cloud: Cloud,
    actor: i64,
    client: Client,
    found: acloud_core::groups::Group,
) -> Result<Value> {
    let group = views::group(&found);
    let members: Vec<Person> = cloud
        .groups
        .members(found.id)
        .await?
        .iter()
        .map(views::person)
        .collect();

    let usage = usage_of(&cloud, &by::person(&cloud, actor, client), found.id).await?;
    let member_ids: Vec<i64> = members.iter().map(|person| person.id).collect();
    let candidates: Vec<Person> = cloud
        .users
        .filtered(&UserFilter::default(), CANDIDATES, 0)
        .await?
        .iter()
        .filter(|user| !user.is_disabled && !member_ids.contains(&user.id))
        .map(views::person)
        .collect();

    Ok(json!({ "group": group, "members": members, "candidates": candidates, "usage": usage }))
}

pub async fn store(cloud: Inject<Cloud>, Valid(input): Valid<NewGroup>) -> Result<Redirect> {
    cloud
        .groups
        .create(&input.name)
        .await
        .map_err(|error| Failure::on_field(error, "name"))?;

    Ok(Redirect::back())
}

pub async fn destroy(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Redirect> {
    cloud.groups.delete(id).await?;

    Ok(Redirect::to("/admin/groups"))
}

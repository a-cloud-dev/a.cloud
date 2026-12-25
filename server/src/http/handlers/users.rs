use acloud_api::{
    AdminUser, DeletedAccountView, GroupView, InvitationView, TeamFolderView, UserFilterView,
};
use acloud_core::Cloud;
use acloud_core::users::deletion::Fate;
use acloud_core::users::{NewUser, UserFilter, UserUpdate};
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::task;

use serde_json::{Value, json};

use crate::http::handlers::admin_users;
use crate::http::handlers::user_deletions::deleted_view;
use crate::http::{Failure, Result};
use crate::support::props::lazy_page;
use crate::support::{Account, retention, views};

const PAGE_SIZE: usize = 100;

#[laravel::query]
pub struct Listing {
    #[default]
    q: String,
    #[default]
    offset: u32,
    #[default]
    role: String,
    #[default]
    status: String,
    #[default]
    group: String,
    #[default]
    factor: String,
}

fn flag(value: &str, yes: &str, no: &str) -> Option<bool> {
    match value {
        v if v == yes => Some(true),
        v if v == no => Some(false),
        _ => None,
    }
}

fn filter_of(listing: &Listing) -> UserFilter {
    UserFilter {
        search: listing.q.trim().to_owned(),
        admin: flag(&listing.role, "admin", "member"),
        disabled: flag(&listing.status, "disabled", "active"),
        group: listing.group.parse().ok(),
        second_factor: flag(&listing.factor, "yes", "no"),
    }
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    username: String,
    #[validate(max_length(120).message("max_length::max"))]
    display_name: Option<String>,
    #[validate(email.message("email"), max_length(254).message("max_length::max"))]
    email: Option<String>,
    #[validate(required.message("required"))]
    password: Password,
    #[serde(default)]
    is_admin: bool,
    #[validate(min_value(0).message("min_value::min"))]
    quota_bytes: Option<i64>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Keep,
    User,
    Team,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Departure {
    mode: Mode,
    target_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct AccountChanges {
    #[validate(required.message("required"), max_length(120).message("max_length::max"))]
    display_name: String,
    #[validate(email.message("email"), max_length(254).message("max_length::max"))]
    email: Option<String>,
    #[serde(default)]
    is_admin: bool,
    #[serde(default)]
    is_disabled: bool,
    #[validate(min_value(0).message("min_value::min"))]
    quota_bytes: Option<i64>,
}

pub async fn index(Query(listing): Query<Listing>, cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Users",
        lazy_page(
            &[
                "users",
                "query",
                "offset",
                "hasMore",
                "deleted",
                "teams",
                "groups",
                "invitations",
                "filters",
            ],
            user_data(Cloud::clone(&cloud), listing),
        ),
    ))
}

async fn user_data(cloud: Cloud, listing: Listing) -> Result<Value> {
    let query = listing.q.trim().to_owned();
    let offset = i64::from(listing.offset);
    let filter = filter_of(&listing);
    let fetched = cloud
        .users
        .filtered(&filter, i64::try_from(PAGE_SIZE + 1).unwrap_or(101), offset)
        .await?;
    let has_more = fetched.len() > PAGE_SIZE;
    let page: Vec<_> = fetched.into_iter().take(PAGE_SIZE).collect();
    let users: Vec<AdminUser> = task::map(page, 8, async |user| {
        let usage = cloud.files.usage(user.id).await?;
        Ok::<_, laravel::Error>(views::admin_user(&user, usage))
    })
    .await?;
    let offset = listing.offset;
    let days = retention::deleted_account_days(&cloud).await?;
    let deleted: Vec<DeletedAccountView> = cloud
        .users
        .deleted()
        .await?
        .iter()
        .map(|account| deleted_view(account, days))
        .collect();
    let teams: Vec<TeamFolderView> = cloud
        .teams
        .list()
        .await?
        .iter()
        .filter(|folder| folder.deleted_at.is_none())
        .map(views::team_folder)
        .collect();

    let group_list = cloud.groups.list().await?;
    let groups: Vec<GroupView> = group_list.iter().map(views::group).collect();
    let invitations: Vec<InvitationView> = cloud
        .users
        .pending_invitations()
        .await?
        .iter()
        .map(|invitation| admin_users::invitation(invitation, &group_list))
        .collect();
    let filters = UserFilterView {
        role: listing.role.clone(),
        status: listing.status.clone(),
        group: filter.group,
        factor: listing.factor.clone(),
    };

    Ok(
        json!({ "users": users, "query": query, "offset": offset, "hasMore": has_more, "deleted": deleted, "teams": teams, "groups": groups, "invitations": invitations, "filters": filters }),
    )
}

pub async fn store(cloud: Inject<Cloud>, Valid(input): Valid<NewAccount>) -> Result<Redirect> {
    let new = NewUser {
        username: input.username,
        display_name: input.display_name.unwrap_or_default(),
        email: input.email,
        password: input.password.as_str().to_owned(),
        is_admin: input.is_admin,
        quota_bytes: input.quota_bytes,
    };
    cloud
        .users
        .create(new)
        .await
        .map_err(|error| Failure::on_field(error, "username"))?;

    Ok(Redirect::back())
}

pub async fn update(
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<AccountChanges>,
) -> Result<Redirect> {
    let update = UserUpdate {
        display_name: input.display_name,
        email: input.email,
        is_admin: input.is_admin,
        is_disabled: input.is_disabled,
        quota_bytes: input.quota_bytes,
    };
    cloud
        .users
        .update(id, &update)
        .await
        .map_err(|error| Failure::on_field(error, "email"))?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Departure>,
) -> Result<Redirect> {
    if account.user.id == id {
        return Err(Failure::invalid("user", "cannot_delete_self"));
    }
    let fate = match (input.mode, input.target_id) {
        (Mode::Keep, _) => Fate::Keep,
        (Mode::User, Some(target)) => Fate::ToUser(target),
        (Mode::Team, Some(target)) => Fate::ToTeamFolder(target),
        _ => return Err(Failure::invalid("targetId", "required")),
    };
    let days = retention::deleted_account_days(&cloud).await?;
    cloud
        .users
        .remove(id, fate, days)
        .await
        .map_err(|error| Failure::on_field(error, "targetId"))?;

    Ok(Redirect::back())
}

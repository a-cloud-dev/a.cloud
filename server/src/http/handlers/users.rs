use crate::identity::confirm;
use crate::support::by;
use crate::support::groups_of;
use acloud_api::{AdminUser, DeletedAccountView, InvitationView, UserFilterView};
use acloud_core::Cloud;
use acloud_core::users::deletion::Fate;
use acloud_core::users::{NewUser, User, UserFilter, UserUpdate};
use acloud_people::groups::Which;
use acloud_people::position::{self, PositionChange};
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use serde_json::{Value, json};

use crate::http::handlers::admin_users;
use crate::http::handlers::user_deletions::deleted_view;
use crate::http::middleware::inertia::language_of;
use crate::http::{Failure, Result};
use crate::support::drive;
use crate::support::props::{every_group, lazy_page, open_teams};
use crate::support::{Account, retention, unmanaged, views};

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
    #[default]
    department: String,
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
        department: Some(listing.department.clone()).filter(|name| !name.is_empty()),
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
    #[validate(min_value(1).message("min_value::min"))]
    quota_bytes: Option<i64>,
    title: Option<String>,
    department: Option<String>,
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
    #[validate(min_value(1).message("min_value::min"))]
    quota_bytes: Option<i64>,
    title: Option<String>,
    department: Option<String>,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(listing): Query<Listing>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Page> {
    let operator = by::operator(&account, &request);
    let language = language_of(&request);
    let query = listing.q.trim().to_owned();
    let offset = listing.offset;
    let filters = UserFilterView {
        role: listing.role.clone(),
        status: listing.status.clone(),
        group: filter_of(&listing).group,
        factor: listing.factor.clone(),
        department: listing.department.clone(),
    };
    let (for_deleted, for_unmanaged, for_teams, for_groups, for_invitations, for_departments) = (
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
    );
    let props = lazy_page(
        &["users", "hasMore"],
        user_data(Cloud::clone(&cloud), listing),
    )
    .with("query", query)
    .with("offset", offset)
    .with("filters", filters)
    .with(
        "deleted",
        inertia::lazy(async move || deleted_accounts(&for_deleted).await),
    )
    .with(
        "unmanaged",
        inertia::lazy(async move || unmanaged::list(&for_unmanaged, &operator, language).await),
    )
    .with(
        "teams",
        inertia::lazy(async move || open_teams(&for_teams).await),
    )
    .with(
        "groups",
        inertia::lazy(async move || every_group(&for_groups).await),
    )
    .with(
        "invitations",
        inertia::lazy(async move || invitations(&for_invitations).await),
    )
    .with(
        "departments",
        inertia::lazy(async move || departments(&for_departments).await),
    );

    Ok(inertia::render("admin/Users", props))
}

async fn user_data(cloud: Cloud, listing: Listing) -> Result<Value> {
    let offset = i64::from(listing.offset);
    let fetched = cloud
        .users
        .filtered(
            &filter_of(&listing),
            i64::try_from(PAGE_SIZE + 1).unwrap_or(101),
            offset,
        )
        .await?;
    let has_more = fetched.len() > PAGE_SIZE;
    let page: Vec<_> = fetched.into_iter().take(PAGE_SIZE).collect();
    let ids: Vec<i64> = page.iter().map(|user| user.id).collect();
    let used = drive::used_by(&cloud, &ids).await?;
    let sources = position::sources(&mut *cloud.base.connection().await?).await?;
    let users: Vec<AdminUser> = page
        .iter()
        .filter_map(|user| Some(views::admin_user(user, *used.get(&user.id)?, &sources)))
        .collect();

    Ok(json!({ "users": users, "hasMore": has_more }))
}

async fn departments(cloud: &Cloud) -> laravel::Result<Vec<String>> {
    Ok(cloud.users.departments().await?)
}

async fn deleted_accounts(cloud: &Cloud) -> laravel::Result<Vec<DeletedAccountView>> {
    let days = retention::deleted_account_days(cloud).await?;
    let deleted = cloud.users.deleted().await?;
    Ok(deleted
        .iter()
        .map(|account| deleted_view(account, days))
        .collect())
}

async fn invitations(cloud: &Cloud) -> laravel::Result<Vec<InvitationView>> {
    let groups = groups_of(cloud, Which::All).await?;
    let pending = acloud_people::invitations::pending(&mut *cloud.base.connection().await?).await?;
    Ok(pending
        .iter()
        .map(|invitation| admin_users::invitation(invitation, &groups))
        .collect())
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<NewAccount>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let position = PositionChange {
        title: input.title,
        department: input.department,
    };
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
        .create_in_groups(&operator.by(&cloud), new, &position, &[])
        .await
        .map_err(|error| Failure::on_field(error, "username"))?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,

    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<AccountChanges>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    if widens(&cloud.users.find(id).await?, &input) {
        confirm::require(&session)?;
    }
    let operator = by::operator(&account, &arrived);
    let position = PositionChange {
        title: input.title,
        department: input.department,
    };
    let update = UserUpdate {
        display_name: input.display_name,
        email: input.email,
        is_admin: input.is_admin,
        is_disabled: input.is_disabled,
        quota_bytes: input.quota_bytes,
    };
    cloud
        .users
        .update_with(&operator.by(&cloud), id, &update, &position)
        .await
        .map_err(|error| Failure::on_field(error, "email"))?;

    Ok(Redirect::back())
}

fn widens(user: &User, changes: &AccountChanges) -> bool {
    let address = changes.email.as_deref().map(str::trim);
    let promotes = changes.is_admin && !user.is_admin;
    let lets_back_in = user.is_disabled && !changes.is_disabled;
    let moves = address.filter(|address| !address.is_empty()) != user.email.as_deref();
    promotes || lets_back_in || moves
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    input: ValidRequest<Departure>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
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
        .remove(&operator.by(&cloud), id, fate, days)
        .await
        .map_err(|error| Failure::on_field(error, "targetId"))?;

    Ok(Redirect::back())
}

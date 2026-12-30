use std::collections::HashMap;

use crate::identity::confirm;
use crate::support::groups_of;
use crate::support::{Account, by};
use acloud_api::{
    AdminSessionView, AdminUser, ImportProblemView, ImportRowView, ImportUsersResult,
    InvitationView, UserDetailView, UserFactorsView,
};
use acloud_base::Ask;
use acloud_base::audit::Filter;
use acloud_base::audit::search;
use acloud_core::Cloud;
use acloud_core::users::UserFilter;
use acloud_core::users::import::{self, Outcome};
use acloud_files::Usage;
use acloud_people::groups::Which;
use acloud_people::groups::{self, Group};
use acloud_people::invitations::Invitation;
use acloud_people::position;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::ValidRequest;

use crate::http::{Failure, Result};
use crate::support::drive;
use crate::support::props::{every_group, open_teams};
use crate::support::views;

const EVENTS: u16 = 20;
const OTHERS: i64 = 500;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct UserGroups {
    group_ids: Vec<i64>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Suspension {
    is_suspended: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    #[validate(required.message("required"), max_length(500000).message("max_length::max"))]
    csv: String,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    all_or_nothing: bool,
}

pub fn invitation(invitation: &Invitation, groups: &[Group]) -> InvitationView {
    InvitationView {
        id: invitation.id,
        email: invitation.email.clone(),
        display_name: invitation.display_name.clone(),
        groups: invitation
            .group_ids
            .iter()
            .filter_map(|id| groups.iter().find(|group| group.id == *id))
            .map(|group| group.name.clone())
            .collect(),
        quota_bytes: invitation.quota_bytes,
        created_at: invitation.created_at,
        expires_at: invitation.expires_at,
    }
}

async fn sessions_of(cloud: &Cloud, id: i64) -> Result<Vec<AdminSessionView>> {
    Ok(cloud
        .identity
        .sessions
        .list(id)
        .await?
        .into_iter()
        .map(|item| AdminSessionView {
            id: item.id,
            device: item.user_agent,
            ip: item.ip,
            method: item.method,
            created_at: item.created_at,
            last_seen_at: item.last_seen_at,
            is_sso: item.is_sso,
        })
        .collect())
}

async fn factors_of(cloud: &Cloud, id: i64) -> Result<UserFactorsView> {
    Ok(UserFactorsView {
        totp: cloud
            .identity
            .factors
            .totp(id)
            .await?
            .is_some_and(|state| state.is_confirmed),
        passkeys: i64::try_from(cloud.identity.passkeys.list(id).await?.len()).unwrap_or(0),
        recovery_remaining: cloud.identity.factors.recovery_remaining(id).await?,
    })
}

async fn events_of(cloud: &Cloud, username: &str) -> Result<Vec<acloud_api::AuditEventView>> {
    let about = Filter {
        object: Some(username.to_owned()),
        ..Filter::default()
    };
    let mut connection = cloud.base.connection().await?;
    let found = search(&mut connection, &about, &Ask::first(EVENTS)).await?;
    Ok(found
        .items
        .into_iter()
        .map(|row| acloud_api::AuditEventView {
            id: row.id,
            at: row.at,
            actor: row.actor_name,
            action: row.action,
            outcome: row.outcome,
            object_type: row.object_type,
            object_id: row.object_id,
            object_label: row.object_label,
            ip: row.ip,
            user_agent: row.user_agent,
            details: row.details.0,
        })
        .collect())
}

pub async fn show(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Page> {
    let found = cloud.users.find(id).await?;
    let (for_detail, for_groups, for_people, for_teams) = (
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
        Cloud::clone(&cloud),
    );
    Ok(inertia::render(
        "admin/User",
        props! {
            detail => inertia::lazy(async move || detail(&for_detail, &found).await),
            groups => inertia::lazy(async move || every_group(&for_groups).await),
            users => inertia::lazy(async move || others(&for_people, id).await),
            teams => inertia::lazy(async move || open_teams(&for_teams).await),
        },
    ))
}

async fn detail(
    cloud: &Cloud,
    found: &acloud_core::users::User,
) -> laravel::Result<UserDetailView> {
    let id = found.id;
    let (usage, groups, sessions, factors, events) = tokio::try_join!(
        async { Ok::<_, crate::http::Failure>(drive::usage_of(cloud, id).await?) },
        async { Ok::<_, crate::http::Failure>(groups_of(cloud, Which::Of(id)).await?) },
        sessions_of(cloud, id),
        factors_of(cloud, id),
        events_of(cloud, &found.username),
    )?;
    let sources = position::sources(&mut *cloud.base.connection().await?).await?;
    Ok(UserDetailView {
        user: views::admin_user(found, usage, &sources),
        groups: groups.iter().map(views::group).collect(),
        sessions,
        factors,
        events,
    })
}

async fn others(cloud: &Cloud, id: i64) -> laravel::Result<Vec<AdminUser>> {
    let people = cloud
        .users
        .filtered(&UserFilter::default(), OTHERS, 0)
        .await?;
    Ok(people
        .iter()
        .filter(|other| other.id != id)
        .map(|other| {
            views::admin_user(
                other,
                Usage {
                    used: 0,
                    trashed: 0,
                    versions: 0,
                    quota: other.quota_bytes,
                },
                &HashMap::new(),
            )
        })
        .collect())
}

pub async fn set_groups(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    input: ValidRequest<UserGroups>,
) -> Result<Redirect> {
    let by = by::person(&cloud, account.user.id, by::client(input.request()));
    let mut tx = cloud.base.begin();
    groups::set_memberships(&mut tx, &by, id, &input.group_ids).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}

pub async fn suspend(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Suspension>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    if !input.is_suspended && cloud.users.find(id).await?.is_disabled {
        confirm::require(&session)?;
    }
    let operator = by::operator(&account, &arrived);
    cloud
        .users
        .set_disabled(&operator.by(&cloud), id, input.is_suspended)
        .await?;

    Ok(Redirect::back())
}

pub async fn end_session(
    Authenticated(account): Authenticated<Account>,

    Params((id, session)): Params<(i64, i64)>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &request);
    cloud.users.find(id).await?;
    cloud
        .identity
        .sessions
        .end_of(&operator.by(&cloud), id, session)
        .await?;

    Ok(Redirect::back())
}

pub async fn confirm_email(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &request);
    cloud
        .users
        .confirm_email(&operator.by(&cloud), id)
        .await
        .map_err(|error| Failure::on_field(error, "email"))?;

    Ok(Redirect::back())
}

pub async fn end_sessions(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &request);
    cloud.users.find(id).await?;
    cloud
        .identity
        .sessions
        .end_others_of(&operator.by(&cloud), id)
        .await?;

    Ok(Redirect::back())
}

fn row_view(outcome: Outcome) -> ImportRowView {
    let row = outcome.row;
    ImportRowView {
        line: i64::try_from(row.line).unwrap_or(0),
        username: row.username,
        display_name: row.display_name,
        email: row.email,
        title: row.title,
        department: row.department,
        groups: row.groups,
        quota_bytes: row.quota_bytes,
        problems: row
            .problems
            .into_iter()
            .map(|problem| ImportProblemView {
                field: problem.field.to_owned(),
                code: problem.code.to_owned(),
                detail: problem.detail,
            })
            .collect(),
        created: outcome.created,
        generated_password: outcome.generated_password,
    }
}

pub async fn import(
    Authenticated(account): Authenticated<Account>,

    cloud: Inject<Cloud>,
    input: ValidRequest<Import>,
) -> Result<Json<ImportUsersResult>> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let rows = import::parse(&input.csv)?;
    let outcomes = cloud
        .users
        .import(
            &operator.by(&cloud),
            rows,
            input.dry_run,
            input.all_or_nothing,
        )
        .await?;
    let created =
        i64::try_from(outcomes.iter().filter(|outcome| outcome.created).count()).unwrap_or(0);

    Ok(Json(ImportUsersResult {
        rows: outcomes.into_iter().map(row_view).collect(),
        created,
    }))
}

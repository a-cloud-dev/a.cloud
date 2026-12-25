use acloud_api::{
    AdminSessionView, AdminUser, GroupView, ImportProblemView, ImportRowView, ImportUsersResult,
    InvitationView, TeamFolderView, UserDetailView, UserFactorsView,
};
use acloud_core::Cloud;
use acloud_core::files::Usage;
use acloud_core::groups::Group;
use acloud_core::identity::AuditFilter;
use acloud_core::users::UserFilter;
use acloud_core::users::import::{self, Outcome};
use acloud_core::users::invitations::Invitation;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::{Failure, Result};
use crate::support::props::lazy_page;
use crate::support::views;

const EVENTS: i64 = 20;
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
    Ok(cloud
        .identity
        .audit
        .search(
            &AuditFilter {
                object: Some(username.to_owned()),
                ..AuditFilter::default()
            },
            EVENTS,
        )
        .await?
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
    Ok(inertia::render(
        "admin/User",
        lazy_page(
            &["detail", "groups", "users", "teams"],
            detail_data(Cloud::clone(&cloud), found),
        ),
    ))
}

async fn detail_data(cloud: Cloud, found: acloud_core::users::User) -> Result<Value> {
    let id = found.id;
    let (usage, user_groups, all_groups, sessions, factors, events, raw_people, raw_teams) = tokio::try_join!(
        async { Ok::<_, crate::http::Failure>(cloud.files.usage(id).await?) },
        async { Ok::<_, crate::http::Failure>(cloud.groups.of_user(id).await?) },
        async { Ok::<_, crate::http::Failure>(cloud.groups.list().await?) },
        sessions_of(&cloud, id),
        factors_of(&cloud, id),
        events_of(&cloud, &found.username),
        async {
            Ok::<_, crate::http::Failure>(
                cloud
                    .users
                    .filtered(&UserFilter::default(), OTHERS, 0)
                    .await?,
            )
        },
        async { Ok::<_, crate::http::Failure>(cloud.teams.list().await?) },
    )?;
    let detail = UserDetailView {
        user: views::admin_user(&found, usage),
        groups: user_groups.iter().map(views::group).collect(),
        sessions,
        factors,
        events,
    };
    let every_group: Vec<GroupView> = all_groups.iter().map(views::group).collect();
    let people: Vec<AdminUser> = raw_people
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
            )
        })
        .collect();
    let teams: Vec<TeamFolderView> = raw_teams
        .iter()
        .filter(|folder| folder.deleted_at.is_none())
        .map(views::team_folder)
        .collect();

    Ok(json!({ "detail": detail, "groups": every_group, "users": people, "teams": teams }))
}

pub async fn set_groups(
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<UserGroups>,
) -> Result<Redirect> {
    cloud.groups.set_for_user(id, &input.group_ids).await?;

    Ok(Redirect::back())
}

pub async fn end_session(
    Params((id, session)): Params<(i64, i64)>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud.users.find(id).await?;
    cloud.identity.sessions.end(id, session).await?;

    Ok(Redirect::back())
}

pub async fn confirm_email(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Redirect> {
    cloud
        .users
        .confirm_email(id)
        .await
        .map_err(|error| Failure::on_field(error, "email"))?;

    Ok(Redirect::back())
}

pub async fn end_sessions(Params(id): Params<i64>, cloud: Inject<Cloud>) -> Result<Redirect> {
    cloud.users.find(id).await?;
    cloud.identity.sessions.end_others(id, None).await?;

    Ok(Redirect::back())
}

fn row_view(outcome: Outcome) -> ImportRowView {
    let row = outcome.row;
    ImportRowView {
        line: i64::try_from(row.line).unwrap_or(0),
        username: row.username,
        display_name: row.display_name,
        email: row.email,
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
    cloud: Inject<Cloud>,
    Valid(input): Valid<Import>,
) -> Result<Json<ImportUsersResult>> {
    let rows = import::parse(&input.csv)?;
    let outcomes = cloud
        .users
        .import(rows, input.dry_run, input.all_or_nothing)
        .await?;
    let created =
        i64::try_from(outcomes.iter().filter(|outcome| outcome.created).count()).unwrap_or(0);

    Ok(Json(ImportUsersResult {
        rows: outcomes.into_iter().map(row_view).collect(),
        created,
    }))
}

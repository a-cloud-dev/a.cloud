use acloud_api::ShareView;
use acloud_base::notices::{Notice, notify};
use acloud_core::Cloud;
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use laravel::hash::Password;
use laravel::prelude::*;

use crate::http::{Failure, Result};
use crate::support::{Account, drive, views};

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum GranteeKind {
    User,
    Group,
    Link,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum RoleName {
    Viewer,
    Editor,
}

#[laravel::input]
pub struct GranteeInput {
    #[validate(required.message("required"))]
    kind: GranteeKind,
    #[validate(min_value(1).message("min_value::min"))]
    id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewShare {
    #[validate(required.message("required"))]
    grantee: GranteeInput,
    #[validate(required.message("required"))]
    role: RoleName,
    expires_at: Option<i64>,
    password: Option<Password>,
}

pub fn permissions(role: RoleName) -> acloud_files::Permissions {
    match role {
        RoleName::Viewer => views::permissions(&acloud_api::Role::Viewer),
        RoleName::Editor => views::permissions(&acloud_api::Role::Editor),
    }
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Json<Vec<ShareView>>> {
    let shares = cloud.shares.of_node(account.user.id, id).await?;
    let base = &laravel::config().app.url;

    Ok(Json(
        shares
            .iter()
            .map(|share| views::share(share, base))
            .collect(),
    ))
}

async fn announce(cloud: &Cloud, account: &Account, recipient: i64, node: i64) {
    if recipient == account.user.id {
        return;
    }
    let Ok(entry) = drive::entry(cloud, account.user.id, node).await else {
        return;
    };
    let href = if entry.node.is_dir {
        format!("/files/folders/{node}")
    } else {
        "/files/shared".to_owned()
    };
    let title = format!(
        "{} shared {} with you",
        account.user.display_name, entry.node.name
    );
    let details = std::collections::BTreeMap::from([
        ("name".to_owned(), entry.node.name.clone()),
        ("by".to_owned(), account.user.display_name.clone()),
    ]);
    let notice = Notice {
        app: "files",
        kind: "shared",
        title: &title,
        details,
        href: Some(&href),
    };
    let mut tx = cloud.base.begin();
    let told = async {
        notify(&mut tx, &[recipient], &notice).await?;
        tx.commit().await
    };
    if let Err(error) = told.await {
        tracing::warn!(%error, "the share could not be announced");
    }
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewShare>,
) -> Result<Response> {
    let grantee = match (input.grantee.kind, input.grantee.id) {
        (GranteeKind::User, Some(user)) => NewGrantee::User(user),
        (GranteeKind::Group, Some(group)) => NewGrantee::Group(group),
        (GranteeKind::Link, _) => NewGrantee::Link,
        _ => {
            return Err(Failure::invalid("grantee", "grantee_required"));
        }
    };
    let terms = ShareTerms {
        permissions: permissions(input.role),
        expires_at: input.expires_at,
        password: input.password.map_or(PasswordChange::Keep, |password| {
            PasswordChange::Set(password.as_str().to_owned())
        }),
    };
    let share = cloud
        .shares
        .create(account.user.id, id, grantee, terms)
        .await?;
    if let NewGrantee::User(recipient) = grantee {
        announce(&cloud, &account, recipient, id).await;
    }
    let view = views::share(&share, &laravel::config().app.url);

    Ok((StatusCode::CREATED, Json(view)).into_response())
}

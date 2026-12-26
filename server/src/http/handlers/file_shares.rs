use acloud_api::ShareView;
use acloud_core::Cloud;
use acloud_files::shares::{Grantee, Of, Terms};
use laravel::hash::Password;
use laravel::prelude::*;

use crate::http::{Failure, Result};
use crate::support::{Account, sharing, views};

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
    let shares = sharing::listed(&cloud, account.user.id, Of::Nodes(&[id])).await?;
    let base = &laravel::config().app.url;

    Ok(Json(
        shares
            .iter()
            .map(|share| views::share(share, base))
            .collect(),
    ))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewShare>,
) -> Result<Response> {
    let grantee = match (input.grantee.kind, input.grantee.id) {
        (GranteeKind::User, Some(user)) => Grantee::Person(user),
        (GranteeKind::Group, Some(group)) => Grantee::Group(group),
        (GranteeKind::Link, _) => Grantee::Link,
        _ => {
            return Err(Failure::invalid("grantee", "grantee_required"));
        }
    };
    let terms = Terms {
        permissions: permissions(input.role),
        expires_at: input.expires_at,
        password: input.password.as_ref().map(Password::as_str),
    };
    let share = sharing::given(&cloud, account.user.id, id, grantee, &terms).await?;
    let view = views::share(&share, &laravel::config().app.url);

    Ok((StatusCode::CREATED, Json(view)).into_response())
}

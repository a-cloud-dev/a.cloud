use crate::support::by::Operator;
use acloud_api::{CreatedInvitation, InviteView};
use acloud_core::Cloud;
use acloud_core::users::invitations::NewInvitation;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_users::invitation;
use crate::http::{Failure, Result};
use crate::identity::audit::{Actor, Object, record};
use crate::identity::login::Arrival;
use crate::support::Account;

const ACCEPT_LIMIT: Limit = Limit::per_minute(10);

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewInvite {
    #[validate(required.message("required"), email.message("email"), max_length(254).message("max_length::max"))]
    email: String,
    #[validate(max_length(120).message("max_length::max"))]
    display_name: Option<String>,
    #[serde(default)]
    group_ids: Vec<i64>,
    #[validate(min_value(0).message("min_value::min"))]
    quota_bytes: Option<i64>,
    #[serde(default = "week")]
    valid_days: i64,
}

const fn week() -> i64 {
    7
}

#[laravel::input]
#[validate(anyone)]
pub struct Acceptance {
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    username: String,
    #[validate(required.message("required"))]
    password: Password,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<NewInvite>,
) -> Result<Json<CreatedInvitation>> {
    let (input, arrived) = input.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let (created, token) = cloud
        .users
        .invite(
            &operator.by(&cloud),
            account.user.id,
            &NewInvitation {
                email: input.email,
                display_name: input.display_name.unwrap_or_default(),
                group_ids: input.group_ids,
                quota_bytes: input.quota_bytes,
                valid_days: input.valid_days,
            },
        )
        .await
        .map_err(|error| Failure::on_field(error, "email"))?;
    let groups = cloud.groups.list().await?;
    let base = laravel::config().app.url.trim_end_matches('/').to_owned();

    Ok(Json(CreatedInvitation {
        invitation: invitation(&created, &groups),
        link: format!("{base}/invite/{token}"),
    }))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &request);
    cloud
        .users
        .revoke_invitation(&operator.by(&cloud), id)
        .await?;

    Ok(Redirect::back())
}

pub async fn show(Params(token): Params<String>, cloud: Inject<Cloud>) -> Result<Page> {
    let found = cloud.users.open_invitation(&token).await?;
    let invite = InviteView {
        email: found.email,
        display_name: found.display_name,
        expires_at: found.expires_at,
    };

    Ok(inertia::render("auth/Invite", props! { invite, token }))
}

pub async fn accept(
    Params(token): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<Acceptance>,
) -> Result<Redirect> {
    let ip = input.request().ip();
    if rate_limit::attempt(&format!("invite:{ip}"), ACCEPT_LIMIT)
        .await?
        .is_err()
    {
        return Err(Failure::invalid("username", "throttled"));
    }
    let arrival = Arrival::of(input.request());
    let user = cloud
        .users
        .accept_invitation(&token, &input.username, input.password.as_str())
        .await
        .map_err(|error| Failure::on_field(error, "username"))?;
    record(
        &cloud,
        &arrival,
        Actor::known(user.id, &user.username),
        "invitation.accept",
        acloud_base::audit::Outcome::Ok,
        Object::user(user.id, &user.username),
        &[],
    )
    .await;

    Ok(Redirect::to("/login"))
}

use crate::support::by::Operator;
use acloud_api::{AdminSecurityOverview, SessionUsageView, TokenUsageView};
use acloud_core::{Cloud, security_overview};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct PasswordPolicy {
    min_length: i64,
}

pub async fn overview(cloud: &Cloud) -> Result<AdminSecurityOverview> {
    let found = security_overview::overview(&cloud.db).await?;

    Ok(AdminSecurityOverview {
        password_min_length: i64::try_from(found.password_min_length).unwrap_or(i64::MAX),
        total_sessions: found.total_sessions,
        session_users: found
            .session_users
            .iter()
            .map(|usage| SessionUsageView {
                id: usage.id,
                display_name: usage.display_name.clone(),
                sessions: usage.sessions,
            })
            .collect(),
        token_users: found
            .token_users
            .iter()
            .map(|usage| TokenUsageView {
                id: usage.id,
                display_name: usage.display_name.clone(),
                app_passwords: usage.app_passwords,
                agent_tokens: usage.agent_tokens,
            })
            .collect(),
    })
}

pub async fn password_policy(
    cloud: Inject<Cloud>,
    Valid(input): Valid<PasswordPolicy>,
) -> Result<Redirect> {
    security_overview::set_password_min_length(&cloud.db, input.min_length)
        .await
        .map_err(|error| crate::http::Failure::on_field(error, "minLength"))?;

    Ok(Redirect::back())
}

pub async fn end_sessions(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &request);
    security_overview::end_everyone_except(&cloud.db, &operator.by(&cloud), account.user.id)
        .await?;

    Ok(Redirect::back())
}

pub async fn revoke_tokens(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &request);
    security_overview::revoke_tokens_of(&cloud.db, &operator.by(&cloud), id).await?;

    Ok(Redirect::back())
}

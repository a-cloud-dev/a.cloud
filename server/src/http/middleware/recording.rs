use acloud_base::audit::Outcome;
use acloud_core::Cloud;
use acloud_nextcloud::basic_credentials;
use acloud_people::groups::Which;
use laravel::http::{Next, Request, Response, StatusCode, middleware};

use crate::http::errors::{Noted, Refused};
use crate::identity::audit::{Actor, Object, record};
use crate::identity::login::Arrival;
use crate::identity::shared::shared;
use crate::identity::trail::{self, Matched};
use crate::support::{Account, groups_of, unmanaged};

const LABEL_FIELDS: [&str; 6] = [
    "username",
    "name",
    "label",
    "slug",
    "displayName",
    "mountpoint",
];

#[middleware]
pub async fn audit_trail(request: Request, next: Next) -> laravel::Result<Response> {
    trace(request, next, false).await
}

#[middleware]
pub async fn audit_trail_stateless(request: Request, next: Next) -> laravel::Result<Response> {
    trace(request, next, true).await
}

async fn trace(mut request: Request, next: Next, stateless: bool) -> laravel::Result<Response> {
    let Some(matched) = trail::find(request.method().as_str(), request.path())
        .filter(|matched| matched.stateless == stateless)
    else {
        return Ok(next.run(request).await);
    };
    let _ = request.load_input().await;
    let arrival = Arrival::of(&request);
    let account: Option<Account> = request.user().await.ok().flatten();
    let basic_login = basic_credentials(&request).map(|(login, _)| login);
    let cloud = laravel::resolve::<Cloud>().await?;
    let shared = shared(&cloud, &matched, &request).await;
    let label = match shared.name {
        Some(name) => name,
        None => label_of(&cloud, &matched, &request).await,
    };
    let response = next.run(request).await;
    let was_refused = response.extensions().get::<Refused>().is_some();
    let outcome = if was_refused || response.status().as_u16() >= 400 {
        Outcome::Fail
    } else {
        Outcome::Ok
    };
    if matched.refusals_only && is_recorded_by_the_core(outcome, &response, account.as_ref()) {
        return Ok(response);
    }
    let is_refused_login = account.is_none() && response.status() == StatusCode::UNAUTHORIZED;
    let claimed_login = basic_login.as_deref().filter(|_| is_refused_login);
    let proven_login = basic_login.as_deref().filter(|_| !is_refused_login);
    let actor = actor_of(account.as_ref(), &cloud, proven_login).await;
    let id = if matched.object == "client" {
        ""
    } else {
        &matched.id
    };
    let object = Object::new(matched.object, id, label);
    let noted = response.extensions().get::<Noted>();
    let details: Vec<(&str, &str)> = claimed_login
        .map(|login| ("claimedLogin", login))
        .into_iter()
        .chain(noted.map(|noted| (noted.key, noted.value.as_str())))
        .chain(shared.receiver.as_deref().map(|with| ("with", with)))
        .collect();
    record(
        &cloud,
        &arrival,
        actor,
        matched.action,
        outcome,
        object,
        &details,
    )
    .await;

    Ok(response)
}

fn is_recorded_by_the_core(
    outcome: Outcome,
    response: &Response,
    account: Option<&Account>,
) -> bool {
    let is_admin = account.is_some_and(|account| account.user.is_admin);
    matches!(outcome, Outcome::Ok) || (is_admin && response.status() == StatusCode::FORBIDDEN)
}

async fn label_of(cloud: &Cloud, matched: &Matched, request: &Request) -> String {
    let known = match (matched.object, matched.id.parse::<i64>()) {
        ("user", Ok(id)) => cloud.users.find(id).await.ok().map(|user| user.username),
        ("group", Ok(id)) => groups_of(cloud, Which::All)
            .await
            .ok()
            .and_then(|groups| groups.into_iter().find(|group| group.id == id))
            .map(|group| group.name),
        ("client", _) => Some(
            cloud
                .tokens
                .flow_client(&matched.id)
                .await
                .unwrap_or_default(),
        ),
        ("provider", Ok(id)) => cloud
            .identity
            .providers
            .find(id)
            .await
            .ok()
            .map(|provider| provider.label),
        ("plugin_resource", Ok(number)) => unmanaged::label(cloud, number).await.ok().flatten(),
        _ => None,
    };
    known
        .or_else(|| name_in_body(request))
        .unwrap_or_else(|| matched.id.clone())
}

fn name_in_body(request: &Request) -> Option<String> {
    let bytes = request.content()?;
    if let Ok(serde_json::Value::Object(fields)) = serde_json::from_slice(bytes) {
        return LABEL_FIELDS
            .iter()
            .find_map(|key| fields.get(*key).and_then(serde_json::Value::as_str))
            .map(str::to_owned);
    }
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(bytes).into_owned().collect();
    LABEL_FIELDS.iter().find_map(|key| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
    })
}

async fn actor_of(account: Option<&Account>, cloud: &Cloud, basic_login: Option<&str>) -> Actor {
    if let Some(account) = account {
        return Actor::known(account.user.id, &account.user.username);
    }
    if let Some(login) = basic_login
        && let Ok(user) = cloud.users.find_by_login(login).await
    {
        return Actor::known(user.id, &user.username);
    }
    Actor::unknown()
}

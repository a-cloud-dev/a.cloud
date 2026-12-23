use acloud_api::CallJoin;
use acloud_core::Cloud;
use acloud_core::capabilities::{Capabilities, CapabilityError, ChatServer, Invocation};
use acloud_core::secret::{random_token, unix_now};
use acloud_matrix::Matrix;
use axum::Extension;
use axum::http::HeaderMap;
use laravel::config::Section;
use laravel::http::StatusCode;
use laravel::prelude::*;

use crate::config::CallsConfig;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_files::{missing, opened};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;
use crate::support::call_entry::{DEVICE_SUFFIX, announcement, audit, device_name, ring};
use crate::support::call_tokens::{self, Participant};
use crate::support::plugin_page::address;

pub(crate) const CALLS: &str = "acloud:platform/calls@1.0.0";

#[laravel::input]
pub struct CallStart {
    #[validate(required.message("required"), max_length(255).message("max_length::max"))]
    room: String,
    #[validate(max_length(2000).message("max_length::max"))]
    to: Option<String>,
}

fn refused(error: CapabilityError) -> Failure {
    match error {
        CapabilityError::Denied => Failure::from(laravel::abort(403)),
        CapabilityError::NotFound => missing(),
        CapabilityError::Invalid(reason) | CapabilityError::Conflict(reason) => {
            Failure::invalid("room", &reason)
        }
        CapabilityError::Limit(reason) => Failure::from(laravel::abort_with(413, reason)),
        CapabilityError::Unavailable => Failure::from(laravel::abort(503)),
    }
}

async fn talker(
    account: &Account,
    zone: &ResolvedZone,
    plugin: &str,
    matrix: &Matrix,
) -> Result<(Inject<Cloud>, Capabilities, Invocation)> {
    let caller = caller(account, zone);
    let (cloud, flight) = opened(plugin, &caller).await?;
    let invocation = flight
        .person_using(plugin, &caller, CALLS)
        .await
        .map_err(|_| Failure::from(laravel::abort(403)))?;
    let server = std::sync::Arc::new(matrix.clone());
    let capabilities =
        Capabilities::new(cloud.db.clone()).with_chat(cloud.chat.clone(), Some(server));
    Ok((cloud, capabilities.with_calls(true), invocation))
}

pub(crate) async fn store(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    matrix: Inject<Matrix>,
    config: Section<CallsConfig>,
    request: Request,
) -> Result<Json<CallJoin>> {
    refuse_other_sites(request.headers())?;
    let livekit = config.livekit().ok_or_else(|| laravel::abort(404))?;
    let input: CallStart = request.parse()?;
    let (cloud, capabilities, invocation) = talker(&account, &zone, &plugin, &matrix).await?;
    let targets = capabilities
        .calls_enter(&invocation, &input.room)
        .await
        .map_err(refused)?;
    let user = &account.user;
    let person = matrix
        .addresses(vec![user.username.clone()])
        .await
        .map_err(|error| laravel::Error::new(500, error))?
        .pop()
        .ok_or_else(|| laravel::abort(404))?;
    let device = device_name(&random_token(DEVICE_SUFFIX));
    let identity = format!("{person}:{device}");
    let alias = call_tokens::matrix_room_name(&input.room);
    let participant = Participant {
        identity: &identity,
        name: &user.display_name,
        room: &alias,
        can_chat: true,
    };
    let minted = call_tokens::mint(&livekit, &participant, unix_now())
        .map_err(|error| laravel::Error::new(500, error))?;
    matrix
        .perform(user.id, announcement(&input.room, &person, &device, &alias))
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
    audit(&cloud, user, &input.room, request.ip().to_string()).await;
    let to = input.to.as_deref().unwrap_or_default();
    if let Some(href) = address(&plugin, to).or_else(|| address(&plugin, "/")) {
        ring(&cloud, user, targets, &href).await;
    }

    Ok(Json(CallJoin {
        url: livekit.url.to_owned(),
        token: minted.token,
        identity,
        room: alias,
    }))
}

pub(crate) async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, room)): Params<(String, String)>,
    matrix: Inject<Matrix>,
    headers: HeaderMap,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let (_, capabilities, invocation) = talker(&account, &zone, &plugin, &matrix).await?;
    capabilities
        .calls_leave(&invocation, &room)
        .await
        .map_err(refused)?;
    Ok(StatusCode::NO_CONTENT)
}

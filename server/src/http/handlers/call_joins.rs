use acloud_api::CallJoin;
use acloud_core::Cloud;
use acloud_core::capabilities::{CALL_DEVICE, CALL_MEMBER, ChatAction, ChatServer};
use acloud_core::chat::View;
use acloud_core::identity::{NewAuditEvent, Outcome};
use acloud_core::secret::{random_token, unix_now};
use acloud_core::users::User;
use acloud_matrix::Matrix;
use laravel::config::Section;
use laravel::prelude::*;
use serde_json::json;

use crate::config::CallsConfig;
use crate::http::Result;
use crate::support::Account;
use crate::support::call_tokens::{self, Participant};

const DEVICE_SUFFIX: usize = 6;
const MEMBERSHIP_MILLISECONDS: u64 = 4 * 60 * 60 * 1000;

#[laravel::input]
pub struct CallTicket {
    #[validate(required)]
    ticket: String,
}

fn announcement(device: &str, alias: &str) -> serde_json::Value {
    let base = laravel::config().app.url.clone();
    let focus = json!({
        "type": "livekit",
        "livekit_alias": alias,
        "livekit_service_url": format!("{}/livekit", base.trim_end_matches('/')),
    });
    json!({
        "application": "m.call",
        "call_id": "",
        "scope": "m.room",
        "device_id": device,
        "expires": MEMBERSHIP_MILLISECONDS,
        "focus_active": { "type": "livekit", "focus_selection": "oldest_membership" },
        "foci_preferred": [focus],
    })
}

async fn audit(cloud: &Cloud, user: &User, room: &str, request: &Request) {
    let event = NewAuditEvent {
        actor_id: Some(user.id),
        actor_name: user.username.clone(),
        action: "chat.call.token".to_owned(),
        outcome: Outcome::Ok,
        object_type: "chat_room".to_owned(),
        object_id: room.to_owned(),
        object_label: room.to_owned(),
        ip: request.ip().to_string(),
        user_agent: "web".to_owned(),
        details: std::collections::BTreeMap::new(),
    };
    if let Err(error) = cloud.identity.audit.record(event).await {
        tracing::error!(%error, "the audit log could not be written");
    }
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    matrix: Inject<Matrix>,
    config: Section<CallsConfig>,
    request: Request,
) -> Result<Json<CallJoin>> {
    let livekit = config.livekit().ok_or_else(|| laravel::abort(404))?;
    let input: CallTicket = request.parse()?;
    let user = &account.user;
    let room = cloud
        .chat
        .redeem_call_ticket(user.id, &input.ticket)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    if cloud.chat.view(&room, user.id).await? != View::Joined {
        return Err(laravel::abort(403).into());
    }
    let address = matrix
        .addresses(vec![user.username.clone()])
        .await
        .map_err(|error| laravel::Error::new(500, error))?
        .pop()
        .ok_or_else(|| laravel::abort(404))?;
    let device = format!(
        "{CALL_DEVICE}{}",
        random_token(DEVICE_SUFFIX).to_uppercase()
    );
    let identity = format!("{address}:{device}");
    let alias = call_tokens::matrix_room_name(&room);
    let participant = Participant {
        identity: &identity,
        name: &user.display_name,
        room: &alias,
        can_chat: true,
    };
    let minted = call_tokens::mint(&livekit, &participant, unix_now())
        .map_err(|error| laravel::Error::new(500, error))?;
    let announced = ChatAction::State {
        room: room.clone(),
        kind: CALL_MEMBER.to_owned(),
        key: format!("_{address}_{device}"),
        content: announcement(&device, &alias),
    };
    matrix
        .perform(user.id, announced)
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
    audit(&cloud, user, &room, &request).await;

    Ok(Json(CallJoin {
        url: livekit.url.to_owned(),
        token: minted.token,
        identity,
        room: alias,
    }))
}

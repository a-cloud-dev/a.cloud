use std::collections::BTreeMap;

use acloud_core::Cloud;
use acloud_core::capabilities::{CALL_DEVICE, CALL_MEMBER, ChatAction};
use acloud_core::identity::{NewAuditEvent, Outcome};
use acloud_core::notifications::NewNotification;
use acloud_core::users::User;
use serde_json::{Value, json};

const MEMBERSHIP_MILLISECONDS: u64 = 4 * 60 * 60 * 1000;

pub const DEVICE_SUFFIX: usize = 6;

pub fn device_name(suffix: &str) -> String {
    format!("{CALL_DEVICE}{}", suffix.to_uppercase())
}

fn membership(device: &str, alias: &str) -> Value {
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

pub fn announcement(room: &str, address: &str, device: &str, alias: &str) -> ChatAction {
    ChatAction::State {
        room: room.to_owned(),
        kind: CALL_MEMBER.to_owned(),
        key: format!("_{address}_{device}"),
        content: membership(device, alias),
    }
}

pub async fn audit(cloud: &Cloud, user: &User, room: &str, ip: String) {
    let event = NewAuditEvent {
        actor_id: Some(user.id),
        actor_name: user.username.clone(),
        action: "chat.call.token".to_owned(),
        outcome: Outcome::Ok,
        object_type: "chat_room".to_owned(),
        object_id: room.to_owned(),
        object_label: room.to_owned(),
        ip,
        user_agent: "web".to_owned(),
        details: BTreeMap::new(),
    };
    if let Err(error) = cloud.identity.audit.record(event).await {
        tracing::error!(%error, "the audit log could not be written");
    }
}

pub async fn ring(cloud: &Cloud, caller: &User, targets: Vec<i64>, href: &str) {
    for person in targets {
        let notification = NewNotification {
            app: "chat",
            kind: "call",
            title: &caller.display_name,
            details: BTreeMap::from([("from".to_owned(), caller.display_name.clone())]),
            href: Some(href),
        };
        if let Err(error) = cloud.notifications.push(person, notification).await {
            tracing::error!(%error, "a call could not be announced");
        }
    }
}

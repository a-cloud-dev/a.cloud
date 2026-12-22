use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use acloud_core::chat::{
    Appended, EncryptionPolicy, MemberChange, Notification, Redaction, RoomTx, StoredEvent, Txn,
};
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::rules::{self, Levels, Standing};
use crate::signer::{Draft, Signer, prune};
use crate::state::Matrix;

const NOTIFYING: [&str; 4] = [
    "m.room.message",
    "m.room.encrypted",
    "m.sticker",
    "m.call.invite",
];

pub struct Prepared {
    pub signer: Arc<Signer>,
    pub server: String,
    pub notifications: Vec<Notification>,
}

pub struct Outgoing {
    pub draft: Draft,
    pub txn: Option<Txn>,
    pub member: Option<MemberChange>,
    pub redacts: Option<StoredEvent>,
}

impl Outgoing {
    pub const fn new(draft: Draft) -> Self {
        Self {
            draft,
            txn: None,
            member: None,
            redacts: None,
        }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

fn auth_event_ids(first: [Option<&StoredEvent>; 3], extra: Option<&StoredEvent>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for event in first.into_iter().flatten().chain(extra) {
        if !ids.contains(&event.event_id) {
            ids.push(event.event_id.clone());
        }
    }
    ids
}

fn redaction_for(target: Option<&StoredEvent>, version: &str) -> ApiResult<Option<Redaction>> {
    let Some(target) = target else {
        return Ok(None);
    };
    let (pruned_canonical, pruned_content) = prune(&target.canonical, version)?;
    Ok(Some(Redaction {
        target_event_id: target.event_id.clone(),
        pruned_canonical,
        pruned_content,
    }))
}

fn membership_state(event: Option<&StoredEvent>) -> Option<String> {
    event
        .and_then(|found| found.content.get("membership"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

impl Matrix {
    async fn notifications(&self, room_id: &str, out: &Outgoing) -> ApiResult<Vec<Notification>> {
        let is_edit = out
            .draft
            .content
            .pointer("/m.relates_to/rel_type")
            .and_then(Value::as_str)
            == Some("m.replace");
        if !NOTIFYING.contains(&out.draft.event_type.as_str()) || is_edit {
            return Ok(Vec::new());
        }
        let chat = &self.cloud.chat;
        let joined = chat
            .member_user_ids(room_id, acloud_core::chat::Membership::Join)
            .await?;
        let members: Vec<(i64, String)> = self.mxids(&joined).await?.into_iter().collect();
        let head = chat.room(room_id).await?;
        let viewer = out.txn.as_ref().map_or(0, |txn| txn.user_id);
        let levels = chat
            .state_event_for(room_id, viewer, "m.room.power_levels", "")
            .await?;
        let create = chat
            .state_event_for(room_id, viewer, "m.room.create", "")
            .await?;
        let thread = out
            .draft
            .content
            .pointer("/m.relates_to/event_id")
            .and_then(Value::as_str)
            .filter(|_| {
                out.draft
                    .content
                    .pointer("/m.relates_to/rel_type")
                    .and_then(Value::as_str)
                    == Some("m.thread")
            })
            .unwrap_or("main")
            .to_owned();
        let evaluation = crate::push::Evaluation {
            room_id,
            version: &head.room_version,
            sender: &out.draft.sender,
            event: json!({
                "type": out.draft.event_type,
                "sender": out.draft.sender,
                "room_id": room_id,
                "content": out.draft.content,
            }),
            power_levels: levels.as_ref().map(|event| &event.content),
            creators: create
                .as_ref()
                .map(crate::rules::creators)
                .unwrap_or_default(),
            members,
            thread,
        };
        self.decide(&evaluation).await
    }

    async fn check_policy(&self, tx: &mut RoomTx, draft: &Draft) -> ApiResult<()> {
        if draft.event_type != "m.room.encryption" {
            return Ok(());
        }
        let policy = tx.head().encryption_policy;
        let algorithm = draft.content.get("algorithm").and_then(Value::as_str);
        if policy == EncryptionPolicy::Forbidden {
            return Err(ApiError::forbidden(
                "Encryption is not allowed in this room",
            ));
        }
        if algorithm.is_none()
            || (tx.state_event("m.room.encryption", "").await?.is_some()
                && algorithm != Some("m.megolm.v1.aes-sha2"))
        {
            return Err(ApiError::forbidden(
                "Encryption cannot be removed or weakened",
            ));
        }
        Ok(())
    }

    pub async fn prepare(&self, room_id: &str, out: &Outgoing) -> ApiResult<Prepared> {
        Ok(Prepared {
            signer: self.signer().await?,
            server: self.server_name().await?,
            notifications: self.notifications(room_id, out).await?,
        })
    }

    pub async fn append(
        &self,
        tx: &mut RoomTx,
        mut out: Outgoing,
        prepared: &Prepared,
    ) -> ApiResult<Appended> {
        if let Some(txn) = &out.txn
            && let Some(replayed) = tx.replay(txn).await?
        {
            return Ok(replayed);
        }
        let auth = tx.auth_state().await?;
        let find = |kind: &str| auth.iter().find(|event| event.event_type == kind);
        let create = tx
            .state_event("m.room.create", "")
            .await?
            .ok_or_else(|| ApiError::unknown("The room has no create event"))?;
        let levels = Levels::new(find("m.room.power_levels"), &create);
        let join_rule = find("m.room.join_rules")
            .and_then(|event| event.content.get("join_rule").and_then(Value::as_str))
            .unwrap_or("invite")
            .to_owned();
        let sender_member = tx.member_event(&out.draft.sender).await?;
        let target_member = match &out.draft.state_key {
            Some(key) if out.draft.event_type == "m.room.member" => tx.member_event(key).await?,
            _ => None,
        };
        let sender_state = membership_state(sender_member.as_ref());
        let target_state = membership_state(target_member.as_ref());
        let standing = Standing {
            sender: sender_state.as_deref(),
            target: target_state.as_deref(),
        };
        let only_create = tx.head().depth <= 1;
        rules::check_event(&levels, &join_rule, &out.draft, &standing, only_create)?;
        self.check_policy(tx, &out.draft).await?;
        self.check_redaction(tx, &levels, &mut out)?;
        let auth_ids = auth_event_ids(
            [
                find("m.room.power_levels"),
                sender_member.as_ref(),
                target_member.as_ref(),
            ],
            find("m.room.join_rules").filter(|_| out.draft.event_type == "m.room.member"),
        );
        let head = tx.head().clone();
        let mut event = prepared.signer.assemble(
            &prepared.server,
            &head.room_version,
            &head,
            &out.draft,
            auth_ids,
            now_ms(),
        )?;
        event.txn = out.txn.take();
        event.member = out.member;
        event.notifications.clone_from(&prepared.notifications);
        event.redaction = redaction_for(out.redacts.as_ref(), &head.room_version)?;
        Ok(tx.insert(event).await?)
    }

    fn check_redaction(&self, _tx: &RoomTx, levels: &Levels, out: &mut Outgoing) -> ApiResult<()> {
        if out.draft.event_type != "m.room.redaction" {
            return Ok(());
        }
        let target = out
            .redacts
            .as_ref()
            .ok_or_else(|| ApiError::missing_param("A redaction names an event"))?;
        let own = target.sender == out.draft.sender;
        if !own && levels.user(&out.draft.sender) < levels.threshold("redact") {
            return Err(ApiError::forbidden("You cannot redact this event"));
        }
        Ok(())
    }

    pub async fn send_one(&self, room_id: &str, out: Outgoing) -> ApiResult<Appended> {
        let prepared = self.prepare(room_id, &out).await?;
        let mut tx = self
            .cloud
            .chat
            .lock_room(room_id)
            .await
            .map_err(|error| match error {
                acloud_core::Error::NotFound => ApiError::not_found("Unknown room"),
                other => other.into(),
            })?;
        match self.append(&mut tx, out, &prepared).await {
            Ok(appended) => {
                tx.commit().await?;
                Ok(appended)
            }
            Err(error) => {
                tx.rollback().await?;
                Err(error)
            }
        }
    }
}

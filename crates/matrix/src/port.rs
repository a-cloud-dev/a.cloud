use acloud_core::capabilities::{
    Addressed, CapabilityError, ChatAction, ChatDone, ChatServer, NewChat, PORT_DEVICE, Performed,
};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use bytes::Bytes;
use serde_json::{Value, json};

use crate::create::{self, CreateRoom};
use crate::error::{ApiError, ApiResult};
use crate::extract::{JsonBody, Session};
use crate::state::Matrix;
use crate::{ids, media, port_rooms, send};

fn refused(error: ApiError) -> CapabilityError {
    let message = error.message().to_owned();
    match error.status() {
        StatusCode::NOT_FOUND => CapabilityError::NotFound,
        StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => CapabilityError::Denied,
        StatusCode::CONFLICT => CapabilityError::Conflict(message),
        StatusCode::TOO_MANY_REQUESTS | StatusCode::PAYLOAD_TOO_LARGE => {
            CapabilityError::Limit(message)
        }
        StatusCode::BAD_REQUEST => CapabilityError::Invalid(message),
        _ => CapabilityError::Unavailable,
    }
}

fn field(body: &Value, name: &str) -> ApiResult<ChatDone> {
    body.get(name)
        .and_then(Value::as_str)
        .map(|found| ChatDone(found.to_owned()))
        .ok_or_else(|| ApiError::unknown("The server did not return an id"))
}

fn nothing<T>(_: T) -> ChatDone {
    ChatDone(String::new())
}

impl Matrix {
    async fn port_session(&self, user_id: i64) -> ApiResult<Session> {
        let user = self.cloud.users.find(user_id).await?;
        let server = self.server_name().await?;
        let username = ids::localpart_of(&user.username);
        Ok(Session {
            user_id,
            device_id: PORT_DEVICE.to_owned(),
            mxid: ids::mxid(&username, &server),
            username,
            address: "plugin".to_owned(),
            token: String::new(),
        })
    }

    async fn port_send(
        &self,
        session: Session,
        room: String,
        kind: String,
        transaction: String,
        content: Value,
    ) -> ApiResult<ChatDone> {
        let path = Path((room, kind, transaction));
        let answer = send::send(State(self.clone()), session, path, JsonBody(content)).await?;
        field(&answer.0, "event_id")
    }

    async fn port_redact(
        &self,
        session: Session,
        room: String,
        event: String,
        transaction: String,
    ) -> ApiResult<ChatDone> {
        let body: send::Redaction = serde_json::from_value(json!({}))
            .map_err(|error| ApiError::bad_json(error.to_string()))?;
        let path = Path((room, event, transaction));
        let answer = send::redact(State(self.clone()), session, path, JsonBody(body)).await?;
        field(&answer.0, "event_id")
    }

    async fn port_create(&self, session: Session, chat: NewChat) -> ApiResult<ChatDone> {
        let mut body: CreateRoom = serde_json::from_value(json!({
            "name": (!chat.name.is_empty()).then_some(chat.name),
            "invite": chat.invite,
            "is_direct": chat.is_direct,
        }))
        .map_err(|error| ApiError::bad_json(error.to_string()))?;
        body.web_encrypted = Some(chat.is_encrypted);
        let answer = create::create(State(self.clone()), session, JsonBody(body)).await?;
        field(&answer.0, "room_id")
    }

    async fn port_upload(
        &self,
        user_id: i64,
        name: String,
        media_type: String,
        bytes: Vec<u8>,
    ) -> ApiResult<ChatDone> {
        let chunks = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(bytes))]);
        let kind = media::clean_type(&media_type);
        let stored = self
            .store_upload(user_id, &kind, Some(&name), chunks)
            .await?;
        let server = self.server_name().await?;
        Ok(ChatDone(media::mxc(&server, &stored.media_id)))
    }

    async fn performed(&self, user_id: i64, action: ChatAction) -> ApiResult<ChatDone> {
        let session = self.port_session(user_id).await?;
        match action {
            ChatAction::Send {
                room,
                kind,
                content,
                transaction,
            } => {
                self.port_send(session, room, kind, transaction, content)
                    .await
            }
            ChatAction::Redact {
                room,
                event,
                transaction,
            } => self.port_redact(session, room, event, transaction).await,
            ChatAction::Create(chat) => self.port_create(session, chat).await,
            ChatAction::Upload {
                name,
                media_type,
                bytes,
            } => self.port_upload(user_id, name, media_type, bytes).await,
            action => self.port_room_action(session, action).await.map(nothing),
        }
    }

    async fn port_room_action(&self, session: Session, action: ChatAction) -> ApiResult<()> {
        match action {
            ChatAction::State {
                room,
                kind,
                key,
                content,
            } => port_rooms::state(self, session, &room, (kind, key), content).await,
            ChatAction::Role {
                room,
                address,
                level,
            } => port_rooms::role(self, session, &room, &address, level).await,
            ChatAction::Invite { room, address } => {
                port_rooms::invite(self, session, room, &address).await
            }
            ChatAction::Join(room) => port_rooms::join(self, session, room).await,
            ChatAction::Leave(room) => port_rooms::leave(self, session, room).await,
            ChatAction::Moderate {
                room,
                address,
                action,
            } => port_rooms::moderate(self, session, room, &address, action).await,
            ChatAction::Typing { room, is_typing } => {
                port_rooms::typing(self, session, room, is_typing).await
            }
            ChatAction::Notify { room, mode } => {
                port_rooms::notify(self, session, &room, mode).await
            }
            _ => Err(ApiError::unknown("Not a room action")),
        }
    }
}

impl ChatServer for Matrix {
    fn perform(&self, user_id: i64, action: ChatAction) -> Performed<'_> {
        Box::pin(async move { self.performed(user_id, action).await.map_err(refused) })
    }

    fn addresses(&self, usernames: Vec<String>) -> Addressed<'_> {
        Box::pin(async move {
            let server = self.server_name().await.map_err(refused)?;
            Ok(usernames
                .iter()
                .map(|username| ids::mxid(&ids::localpart_of(username), &server))
                .collect())
        })
    }

    fn typing_in(&self, room: &str) -> Vec<String> {
        self.typing.users(room)
    }
}

use axum::extract::{Path, Query, State};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::extract::{JsonBody, Session};
use crate::state::Matrix;
use crate::{ephemeral, membership, push_rules, room_api};

const POWER_LEVELS: &str = "m.room.power_levels";

fn read<T: DeserializeOwned>(value: Value) -> ApiResult<JsonBody<T>> {
    serde_json::from_value(value)
        .map(JsonBody)
        .map_err(|error| ApiError::bad_json(error.to_string()))
}

pub async fn state(
    matrix: &Matrix,
    session: Session,
    room: &str,
    (kind, key): (String, String),
    content: Value,
) -> ApiResult<()> {
    let path = Path((room.to_owned(), kind, key));
    let _ = room_api::set_state(State(matrix.clone()), session, path, JsonBody(content)).await?;
    Ok(())
}

pub async fn role(
    matrix: &Matrix,
    session: Session,
    room: &str,
    address: &str,
    level: i64,
) -> ApiResult<()> {
    let current = matrix
        .cloud
        .chat
        .state_event_for(room, session.user_id, POWER_LEVELS, "")
        .await?
        .ok_or_else(|| ApiError::not_found("The room has no power levels"))?;
    let mut content = current.content;
    let users = content
        .as_object_mut()
        .ok_or_else(|| ApiError::unknown("Unreadable power levels"))?
        .entry("users")
        .or_insert_with(|| json!({}));
    if let Some(map) = users.as_object_mut() {
        if level == 0 {
            map.remove(address);
        } else {
            map.insert(address.to_owned(), json!(level));
        }
    }
    state(
        matrix,
        session,
        room,
        (POWER_LEVELS.to_owned(), String::new()),
        content,
    )
    .await
}

pub async fn invite(
    matrix: &Matrix,
    session: Session,
    room: String,
    address: &str,
) -> ApiResult<()> {
    let body = read(json!({ "user_id": address }))?;
    let _ = membership::invite(State(matrix.clone()), session, Path(room), body).await?;
    Ok(())
}

pub async fn join(matrix: &Matrix, session: Session, room: String) -> ApiResult<()> {
    let _ = membership::join(State(matrix.clone()), session, Path(room)).await?;
    Ok(())
}

pub async fn leave(matrix: &Matrix, session: Session, room: String) -> ApiResult<()> {
    let body = read(json!({}))?;
    let _ = membership::leave(State(matrix.clone()), session, Path(room), body).await?;
    Ok(())
}

pub async fn moderate(
    matrix: &Matrix,
    session: Session,
    room: String,
    address: &str,
    action: &str,
) -> ApiResult<()> {
    let target = read(json!({ "user_id": address }))?;
    let (state, path) = (State(matrix.clone()), Path(room));
    let _ = match action {
        "kick" => membership::kick(state, session, path, target).await?,
        "ban" => membership::ban(state, session, path, target).await?,
        "unban" => membership::unban(state, session, path, target).await?,
        _ => return Err(ApiError::invalid_param("Unknown moderation action")),
    };
    Ok(())
}

pub async fn typing(
    matrix: &Matrix,
    session: Session,
    room: String,
    is_typing: bool,
) -> ApiResult<()> {
    let body = read(json!({ "typing": is_typing, "timeout": 8000 }))?;
    let path = Path((room, session.mxid.clone()));
    let _ = ephemeral::typing(State(matrix.clone()), session, path, body).await?;
    Ok(())
}

pub async fn notify(matrix: &Matrix, session: Session, room: &str, mode: &str) -> ApiResult<()> {
    let mute = format!("acloud-mute-{room}");
    let quiet = room.to_owned();
    for (kind, id) in [("override", &mute), ("room", &quiet)] {
        let path = Path(("global".to_owned(), kind.to_owned(), id.clone()));
        let removed = push_rules::remove(State(matrix.clone()), session.clone(), path).await;
        if let Err(error) = removed
            && error.status() != axum::http::StatusCode::NOT_FOUND
        {
            return Err(error);
        }
    }
    let (kind, id, rule) = match mode {
        "all" => return Ok(()),
        "mentions" => ("room", quiet, json!({ "actions": [] })),
        "mute" => (
            "override",
            mute,
            json!({
                "actions": [],
                "conditions": [{ "kind": "event_match", "key": "room_id", "pattern": room }],
            }),
        ),
        _ => return Err(ApiError::invalid_param("Unknown notification mode")),
    };
    let placement =
        serde_json::from_value(json!({})).map_err(|error| ApiError::bad_json(error.to_string()))?;
    let path = Path(("global".to_owned(), kind.to_owned(), id));
    let _ = push_rules::put(
        State(matrix.clone()),
        session,
        path,
        Query(placement),
        read(rule)?,
    )
    .await?;
    Ok(())
}

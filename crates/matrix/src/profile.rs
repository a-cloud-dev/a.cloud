use acloud_core::users::{User, UserUpdate};
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::json;

use crate::error::{ApiError, ApiResult};
use crate::extract::{JsonBody, Session};
use crate::ids;
use crate::limits::Bucket;
use crate::state::Matrix;

#[derive(Deserialize)]
pub struct DisplayName {
    displayname: Option<String>,
}

pub async fn local_user(matrix: &Matrix, user_id: &str) -> ApiResult<User> {
    let server = matrix.server_name().await?;
    let name = ids::local_username(user_id, &server)
        .ok_or_else(|| ApiError::not_found("User not found"))?;
    Ok(matrix.cloud.users.find_by_username(&name).await?)
}

pub async fn show(
    State(matrix): State<Matrix>,
    _session: Session,
    Path(user_id): Path<String>,
) -> ApiResult {
    let user = local_user(&matrix, &user_id).await?;
    Ok(Json(json!({ "displayname": user.display_name })))
}

pub async fn displayname(
    State(matrix): State<Matrix>,
    _session: Session,
    Path(user_id): Path<String>,
) -> ApiResult {
    let user = local_user(&matrix, &user_id).await?;
    Ok(Json(json!({ "displayname": user.display_name })))
}

pub async fn avatar_url(
    State(matrix): State<Matrix>,
    _session: Session,
    Path(user_id): Path<String>,
) -> ApiResult {
    local_user(&matrix, &user_id).await?;
    Ok(Json(json!({})))
}

pub async fn set_displayname(
    State(matrix): State<Matrix>,
    session: Session,
    Path(user_id): Path<String>,
    JsonBody(body): JsonBody<DisplayName>,
) -> ApiResult {
    if user_id != session.mxid {
        return Err(ApiError::forbidden(
            "You cannot change another user's profile",
        ));
    }
    let name = body
        .displayname
        .map(|name| name.trim().chars().take(120).collect::<String>())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| ApiError::invalid_param("displayname must not be empty"))?;
    let user = matrix.cloud.users.find(session.user_id).await?;
    matrix
        .cloud
        .users
        .update(
            user.id,
            &UserUpdate {
                display_name: name,
                email: user.confirmed_email().map(str::to_owned),
                is_admin: user.is_admin,
                is_disabled: user.is_disabled,
                quota_bytes: user.quota_bytes,
            },
        )
        .await?;
    Ok(Json(json!({})))
}

pub async fn presence(
    State(matrix): State<Matrix>,
    _session: Session,
    Path(user_id): Path<String>,
) -> ApiResult {
    local_user(&matrix, &user_id).await?;
    Ok(Json(json!({ "presence": "offline" })))
}

pub async fn set_presence(
    session: Session,
    Path(user_id): Path<String>,
    JsonBody(_body): JsonBody<serde_json::Value>,
) -> ApiResult {
    if user_id != session.mxid {
        return Err(ApiError::forbidden(
            "You cannot set the presence of another user",
        ));
    }
    Ok(Json(json!({})))
}

pub async fn openid_token(
    State(matrix): State<Matrix>,
    session: Session,
    Path(user_id): Path<String>,
) -> ApiResult {
    if user_id != session.mxid {
        return Err(ApiError::forbidden(
            "You can only ask for your own OpenID token",
        ));
    }
    matrix
        .limits
        .hit(Bucket::KeyUpload, &format!("openid:{}", session.user_id))?;
    let (token, lifetime) = matrix
        .cloud
        .chat
        .issue_openid_token(session.user_id)
        .await?;
    Ok(Json(json!({
        "access_token": token,
        "token_type": "Bearer",
        "matrix_server_name": matrix.server_name().await?,
        "expires_in": lifetime,
    })))
}

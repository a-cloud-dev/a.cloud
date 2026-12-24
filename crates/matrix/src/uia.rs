use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::extract::Session;
use crate::limits::Bucket;
use crate::state::Matrix;
use acloud_core::secret::random_token;

const PASSWORD_STAGE: &str = "m.login.password";

fn challenge() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "M_FORBIDDEN",
        "Authentication required",
    )
    .with(json!({
        "flows": [{ "stages": [PASSWORD_STAGE] }],
        "params": {},
        "session": random_token(24),
    }))
}

impl Matrix {
    pub async fn require_password(&self, session: &Session, auth: Option<&Value>) -> ApiResult<()> {
        let Some(auth) = auth.filter(|auth| auth.get("type").is_some()) else {
            return Err(challenge());
        };
        if auth.get("type").and_then(Value::as_str) != Some(PASSWORD_STAGE) {
            return Err(challenge());
        }
        let key = format!("uia:{}", session.user_id);
        if self.limits.is_blocked(Bucket::Login, &key) {
            return Err(ApiError::limited(60_000));
        }
        let password = auth
            .get("password")
            .and_then(Value::as_str)
            .ok_or_else(challenge)?;
        match self
            .cloud
            .users
            .verify_password_of(session.user_id, password)
            .await
        {
            Ok(_) => Ok(()),
            _ => {
                self.limits.fail(Bucket::Login, &key);
                Err(challenge()
                    .with(json!({ "errcode": "M_FORBIDDEN", "error": "Invalid password" })))
            }
        }
    }
}

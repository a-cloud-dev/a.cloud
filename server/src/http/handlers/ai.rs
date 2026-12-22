use acloud_api::{
    AiBlockActionRequest, AiBlockActionResponse, AiChatRequest, AiChatResponse, AiConfirmResponse,
    AiContext, AiHistoryItem, AiPublicStatus,
};
use acloud_core::Cloud;
use acloud_mail::web::WebMail;
use acloud_matrix::Matrix;
use axum::Extension;
use laravel::http::sse::EventStream;
use laravel::prelude::*;
use serde_json::Value;

use crate::ai::tools::ToolEnv;
use crate::ai::{agent, block_actions, settings};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;

#[laravel::input]
#[serde(rename_all = "camelCase")]
pub struct HistoryItemInput {
    #[validate(required.message("required"), max_length(32))]
    role: String,
    #[validate(required.message("required"), max_length(8000))]
    content: String,
}

#[laravel::input]
#[serde(rename_all = "camelCase")]
pub struct ContextInput {
    #[validate(required.message("required"), max_length(64))]
    app: String,
    #[validate(required.message("required"), max_length(512))]
    path: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    file_id: Option<i64>,
    #[serde(default)]
    file_kind: Option<String>,
    #[serde(default)]
    room_id: Option<String>,
    #[serde(default)]
    thread_id: Option<i64>,
    #[serde(default)]
    page_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ChatInput {
    #[validate(max_items(30))]
    messages: Vec<HistoryItemInput>,
    context: ContextInput,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmInput {
    #[validate(required.message("required"), max_length(128))]
    token: String,
    approve: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct BlockActionInput {
    #[validate(required.message("required"), max_length(64))]
    action: String,
    #[validate(required.message("required"), max_length(64))]
    block_kind: String,
    #[serde(default)]
    payload: Value,
}

fn to_chat_request(input: ChatInput) -> AiChatRequest {
    AiChatRequest {
        messages: input
            .messages
            .into_iter()
            .map(|m| AiHistoryItem {
                role: m.role,
                content: m.content,
            })
            .collect(),
        context: AiContext {
            app: input.context.app,
            path: input.context.path,
            title: input.context.title,
            file_id: input.context.file_id,
            file_kind: input.context.file_kind,
            room_id: input.context.room_id,
            thread_id: input.context.thread_id,
            page_id: input.context.page_id,
        },
    }
}

pub async fn status(cloud: Inject<Cloud>) -> Result<Json<AiPublicStatus>> {
    let loaded = settings::load(&cloud).await;
    Ok(Json(loaded.public_status()))
}

pub async fn chat(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    webmail: Inject<WebMail>,
    matrix: Inject<Matrix>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ChatInput>,
) -> Result<Json<AiChatResponse>> {
    let loaded = settings::load(&cloud).await;
    if !loaded.enabled {
        return Err(Failure::invalid("ai", "disabled"));
    }
    let env = ToolEnv {
        account: &account,
        cloud: &cloud,
        webmail: &webmail,
        matrix: &matrix,
        snapshot: &resolved.snapshot,
        trust: &resolved.trust,
    };
    let req = to_chat_request(input);
    let answer = agent::run_chat(&env, &loaded, &req)
        .await
        .map_err(|error| laravel::abort_with(502, error))?;
    Ok(Json(answer))
}

pub async fn chat_stream(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    webmail: Inject<WebMail>,
    matrix: Inject<Matrix>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ChatInput>,
) -> Result<EventStream> {
    let loaded = settings::load(&cloud).await;
    if !loaded.enabled {
        return Err(Failure::invalid("ai", "disabled"));
    }
    let req = to_chat_request(input);
    let cloud = Cloud::clone(&cloud);
    let webmail = WebMail::clone(&webmail);
    let matrix = Matrix::clone(&matrix);
    Ok(EventStream::channel(async move |sender| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let runner = async move {
            let env = ToolEnv {
                account: &account,
                cloud: &cloud,
                webmail: &webmail,
                matrix: &matrix,
                snapshot: &resolved.snapshot,
                trust: &resolved.trust,
            };
            agent::run_chat_stream(&env, &loaded, &req, tx).await;
        };
        let forward = async move {
            while let Some(event) = rx.recv().await {
                if sender.send(Json(event)).await.is_err() {
                    break;
                }
            }
        };
        tokio::join!(runner, forward);
        Ok(())
    }))
}

pub async fn confirm(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    webmail: Inject<WebMail>,
    matrix: Inject<Matrix>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ConfirmInput>,
) -> Result<Json<AiConfirmResponse>> {
    let loaded = settings::load(&cloud).await;
    if !loaded.enabled {
        return Err(Failure::invalid("ai", "disabled"));
    }
    let env = ToolEnv {
        account: &account,
        cloud: &cloud,
        webmail: &webmail,
        matrix: &matrix,
        snapshot: &resolved.snapshot,
        trust: &resolved.trust,
    };
    let answer = agent::confirm(&env, &loaded, &input.token, input.approve)
        .await
        .map_err(|error| laravel::abort_with(400, error))?;
    Ok(Json(answer))
}

pub async fn block_action(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    webmail: Inject<WebMail>,
    matrix: Inject<Matrix>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<BlockActionInput>,
) -> Result<Json<AiBlockActionResponse>> {
    let loaded = settings::load(&cloud).await;
    if !loaded.enabled {
        return Err(Failure::invalid("ai", "disabled"));
    }
    let env = ToolEnv {
        account: &account,
        cloud: &cloud,
        webmail: &webmail,
        matrix: &matrix,
        snapshot: &resolved.snapshot,
        trust: &resolved.trust,
    };
    let req = AiBlockActionRequest {
        action: input.action,
        block_kind: input.block_kind,
        payload: input.payload,
    };
    let answer = block_actions::run(&env, &req)
        .await
        .map_err(|error| laravel::abort_with(400, error))?;
    Ok(Json(answer))
}

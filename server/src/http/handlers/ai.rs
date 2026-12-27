use acloud_api::{
    AiBlockActionRequest, AiBlockActionResponse, AiChatRequest, AiChatResponse, AiConfirmResponse,
    AiContext, AiHistoryItem, AiPublicStatus,
};
use acloud_assistant::settings::{self, StoredAiSettings};
use acloud_assistant::{Env, Person, export};
use acloud_core::Cloud;
use axum::Extension;
use laravel::http::sse::EventStream;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::identity::vault;
use crate::support::{Account, drive};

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
        },
    }
}

async fn enabled(cloud: &Cloud) -> Result<StoredAiSettings> {
    let loaded = settings::load(cloud).await;
    if !loaded.enabled {
        return Err(Failure::invalid("ai", "disabled"));
    }
    Ok(loaded)
}

fn env<'a>(
    account: &'a Account,
    cloud: &'a Cloud,
    resolved: &'a ResolvedZone,
    settings: &StoredAiSettings,
) -> Env<'a> {
    Env {
        person: Person {
            id: account.user.id,
            name: &account.user.display_name,
        },
        key: settings.api_key(vault::opened),
        cloud,
        snapshot: &resolved.snapshot,
        trust: &resolved.trust,
    }
}

pub async fn status(cloud: Inject<Cloud>) -> Result<Json<AiPublicStatus>> {
    let loaded = settings::load(&cloud).await;
    Ok(Json(loaded.public_status()))
}

pub async fn chat(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ChatInput>,
) -> Result<Json<AiChatResponse>> {
    let loaded = enabled(&cloud).await?;
    let env = env(&account, &cloud, &resolved, &loaded);
    let req = to_chat_request(input);
    let answer = acloud_assistant::run_chat(&env, &loaded, &req)
        .await
        .map_err(|fault| laravel::abort_with(502, json!(fault).to_string()))?;
    Ok(Json(answer))
}

pub async fn chat_stream(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ChatInput>,
) -> Result<EventStream> {
    let loaded = enabled(&cloud).await?;
    let req = to_chat_request(input);
    let cloud = Cloud::clone(&cloud);
    Ok(EventStream::channel(async move |sender| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let runner = async move {
            let env = env(&account, &cloud, &resolved, &loaded);
            acloud_assistant::run_chat_stream(&env, &loaded, &req, tx).await;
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
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<ConfirmInput>,
) -> Result<Json<AiConfirmResponse>> {
    let loaded = enabled(&cloud).await?;
    let env = env(&account, &cloud, &resolved, &loaded);
    let answer = acloud_assistant::confirm(&env, &loaded, &input.token, input.approve)
        .await
        .map_err(|error| laravel::abort_with(400, error))?;
    Ok(Json(answer))
}

pub async fn block_action(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Extension(resolved): Extension<ResolvedZone>,
    Valid(input): Valid<BlockActionInput>,
) -> Result<Json<AiBlockActionResponse>> {
    let loaded = enabled(&cloud).await?;
    let env = env(&account, &cloud, &resolved, &loaded);
    let req = AiBlockActionRequest {
        action: input.action,
        block_kind: input.block_kind,
        payload: input.payload,
    };
    let by = drive::person(&cloud, account.user.id);
    let answer = export::run(&env, &by, &req)
        .await
        .map_err(|error| laravel::abort_with(400, error))?;
    Ok(Json(answer))
}

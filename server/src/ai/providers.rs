use std::borrow::Cow;
use std::sync::LazyLock;
use std::time::Duration;

use acloud_api::{AiProviderKind, AiTestResult};
use acloud_outbound::{Client, Policy, Settings};
use laravel::http::client::reqwest;
use serde_json::{Value, json};

use crate::ai::providers_probe;
use crate::ai::providers_vendor::{call_anthropic, call_gemini};
use crate::ai::settings::{StoredAiSettings, may_stand_inside, validate_endpoint, validate_model};

const TIMEOUT: Duration = Duration::from_secs(90);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const MAX_COMPLETION_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const MAX_PROBE_BYTES: usize = 512 * 1024;
const MAX_ERROR_CHARS: usize = 240;

static PUBLIC_CLIENT: LazyLock<Result<Client, String>> =
    LazyLock::new(|| client(&Policy::public()));

static LOCAL_CLIENT: LazyLock<Result<Client, String>> =
    LazyLock::new(|| client(&Policy::chosen_by_an_administrator()));

fn client(policy: &Policy) -> Result<Client, String> {
    policy
        .client(Settings {
            agent: "a.cloud-ai",
            timeout: Some(TIMEOUT),
            connect_timeout: Some(CONNECT_TIMEOUT),
            ..Settings::default()
        })
        .map_err(|error| error.to_string())
}

#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: Cow<'static, str>,
    pub app: Cow<'static, str>,
    pub write: bool,
    pub description: Cow<'static, str>,
    pub parameters: Value,
}

#[derive(Clone, Debug)]
pub struct LlmMessage {
    pub role: String,
    pub content: String,
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    pub tool_calls: Vec<LlmToolCall>,
    pub images_b64: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct LlmToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug)]
pub struct LlmReply {
    pub text: String,
    pub tool_calls: Vec<LlmToolCall>,
}

pub(crate) struct CallCtx<'a> {
    pub client: &'a Client,
    pub base: &'a str,
    pub key: Option<&'a str>,
    pub model: &'a str,
    pub system: &'a str,
    pub messages: &'a [LlmMessage],
    pub tools: &'a [ToolSpec],
}

pub(crate) fn client_for(provider: AiProviderKind) -> Result<&'static Client, String> {
    let slot = if may_stand_inside(provider) {
        &*LOCAL_CLIENT
    } else {
        &*PUBLIC_CLIENT
    };
    slot.as_ref().map_err(Clone::clone)
}

pub(crate) async fn read_capped_bytes(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if out.len().saturating_add(chunk.len()) > limit {
            return Err("provider response exceeded size limit".to_owned());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

pub(crate) async fn send_json_capped(
    request: reqwest::RequestBuilder,
    limit: usize,
    provider: &str,
) -> Result<Value, String> {
    let response = request.send().await.map_err(|e| e.to_string())?;
    let status = response.status();
    let bytes = read_capped_bytes(response, limit).await?;
    if !status.is_success() {
        let raw = String::from_utf8_lossy(&bytes);
        let snippet: String = raw
            .chars()
            .filter(|ch| !ch.is_control())
            .take(MAX_ERROR_CHARS)
            .collect();
        return Err(format!("{provider} error {status}: {snippet}"));
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

pub async fn complete(
    settings: &StoredAiSettings,
    system: &str,
    messages: &[LlmMessage],
    tools: &[ToolSpec],
) -> Result<LlmReply, String> {
    let client = client_for(settings.provider)?;
    let base = validate_endpoint(settings.provider, &settings.endpoint)?;
    let model = validate_model(&settings.model)?;
    let key = settings.api_key();
    let ctx = CallCtx {
        client,
        base: &base,
        key: key.as_deref(),
        model: &model,
        system,
        messages,
        tools,
    };
    match settings.provider {
        AiProviderKind::Ollama | AiProviderKind::OllamaCloud => call_ollama(&ctx).await,
        AiProviderKind::OpenAi => call_openai(&ctx).await,
        AiProviderKind::Anthropic => call_anthropic(&ctx).await,
        AiProviderKind::Gemini => call_gemini(&ctx).await,
    }
}

pub async fn test_connection(settings: &StoredAiSettings) -> AiTestResult {
    providers_probe::test_connection(settings).await
}

fn openai_tools(tools: &[ToolSpec]) -> Vec<Value> {
    tools
        .iter()
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters,
                }
            })
        })
        .collect()
}

async fn call_ollama(ctx: &CallCtx<'_>) -> Result<LlmReply, String> {
    let mut wire = vec![json!({"role": "system", "content": ctx.system})];
    for msg in ctx.messages {
        let mut entry = json!({"role": msg.role, "content": msg.content});
        if !msg.images_b64.is_empty() {
            entry["images"] = json!(msg.images_b64);
        }
        if !msg.tool_calls.is_empty() {
            entry["tool_calls"] = json!(
                msg.tool_calls
                    .iter()
                    .map(|tc| json!({"function": {"name": tc.name, "arguments": tc.arguments}}))
                    .collect::<Vec<_>>()
            );
        }
        wire.push(entry);
    }
    let body = json!({
        "model": ctx.model,
        "messages": wire,
        "tools": openai_tools(ctx.tools),
        "stream": false,
    });
    let mut req = ctx
        .client
        .request(reqwest::Method::POST, &format!("{}/api/chat", ctx.base))
        .map_err(|error| error.to_string())?
        .json(&body);
    if let Some(token) = ctx.key {
        req = req.bearer_auth(token);
    }
    let parsed = send_json_capped(req, MAX_COMPLETION_BYTES, "Ollama").await?;
    let msg = &parsed["message"];
    Ok(LlmReply {
        text: msg["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls: parse_calls(&msg["tool_calls"]),
    })
}

fn parse_calls(value: &Value) -> Vec<LlmToolCall> {
    value
        .as_array()
        .map(|arr| {
            arr.iter()
                .enumerate()
                .filter_map(|(idx, item)| {
                    let func = &item["function"];
                    let name = func["name"].as_str()?.to_owned();
                    let arguments = match &func["arguments"] {
                        Value::String(s) => serde_json::from_str(s).unwrap_or(json!({})),
                        other => other.clone(),
                    };
                    Some(LlmToolCall {
                        id: item["id"]
                            .as_str()
                            .map_or_else(|| format!("call_{idx}"), str::to_owned),
                        name,
                        arguments,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn call_openai(ctx: &CallCtx<'_>) -> Result<LlmReply, String> {
    let mut wire = vec![json!({"role": "system", "content": ctx.system})];
    for msg in ctx.messages {
        if msg.role == "tool" {
            wire.push(json!({
                "role": "tool",
                "tool_call_id": msg.tool_call_id.as_deref().unwrap_or("call_0"),
                "content": msg.content,
            }));
        } else if !msg.tool_calls.is_empty() {
            let calls: Vec<Value> = msg
                .tool_calls
                .iter()
                .map(|tc| {
                    json!({
                        "id": tc.id,
                        "type": "function",
                        "function": {"name": tc.name, "arguments": tc.arguments.to_string()},
                    })
                })
                .collect();
            wire.push(json!({"role": "assistant", "content": msg.content, "tool_calls": calls}));
        } else {
            wire.push(json!({"role": msg.role, "content": msg.content}));
        }
    }
    let body = json!({"model": ctx.model, "messages": wire, "tools": openai_tools(ctx.tools)});
    let mut req = ctx
        .client
        .request(
            reqwest::Method::POST,
            &format!("{}/chat/completions", ctx.base),
        )
        .map_err(|error| error.to_string())?
        .json(&body);
    if let Some(token) = ctx.key {
        req = req.bearer_auth(token);
    }
    let parsed = send_json_capped(req, MAX_COMPLETION_BYTES, "OpenAI").await?;
    let msg = &parsed["choices"][0]["message"];
    Ok(LlmReply {
        text: msg["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls: parse_calls(&msg["tool_calls"]),
    })
}

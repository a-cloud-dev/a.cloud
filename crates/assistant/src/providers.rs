use std::borrow::Cow;
use std::sync::LazyLock;
use std::time::Duration;

use acloud_api::{AiFault, AiProviderKind};
use acloud_outbound::{Client, Policy, Settings};
use reqwest::{Method, RequestBuilder};
use serde_json::{Value, json};

use crate::fault::{logged, of_answer};
use crate::settings::{StoredAiSettings, may_stand_inside, validate_endpoint, validate_model};
use crate::vendor::{call_anthropic, call_gemini};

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
    pub service: Service,
    pub key: Option<&'a str>,
    pub model: &'a str,
    pub system: &'a str,
    pub messages: &'a [LlmMessage],
    pub tools: &'a [ToolSpec],
}

pub(crate) struct Service {
    pub client: &'static Client,
    pub base: String,
    pub name: &'static str,
}

const fn name_of(provider: AiProviderKind) -> &'static str {
    match provider {
        AiProviderKind::Ollama | AiProviderKind::OllamaCloud => "Ollama",
        AiProviderKind::OpenAi => "OpenAI",
        AiProviderKind::Anthropic => "Anthropic",
        AiProviderKind::Gemini => "Gemini",
    }
}

impl Service {
    pub(crate) fn of(settings: &StoredAiSettings) -> Result<Self, AiFault> {
        let name = name_of(settings.provider);
        let slot = if may_stand_inside(settings.provider) {
            &*LOCAL_CLIENT
        } else {
            &*PUBLIC_CLIENT
        };
        let client = slot
            .as_ref()
            .map_err(|error| logged(AiFault::Unreachable, name, error))?;
        let base = validate_endpoint(settings.provider, &settings.endpoint)
            .map_err(|error| logged(AiFault::AddressRefused, name, error))?;
        Ok(Self { client, base, name })
    }

    pub(crate) fn request(&self, method: Method, path: &str) -> Result<RequestBuilder, AiFault> {
        self.client
            .request(method, &format!("{}{path}", self.base))
            .map_err(|error| logged(AiFault::AddressRefused, self.name, error))
    }

    pub(crate) async fn answer(
        &self,
        request: RequestBuilder,
        limit: usize,
    ) -> Result<Value, AiFault> {
        let lost = |error| logged(AiFault::Unreachable, self.name, error);
        let mut response = request.send().await.map_err(lost)?;
        let status = response.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(lost)? {
            if bytes.len().saturating_add(chunk.len()) > limit {
                return Err(logged(AiFault::Unreadable, self.name, "too long an answer"));
            }
            bytes.extend_from_slice(&chunk);
        }
        if !status.is_success() {
            let raw = String::from_utf8_lossy(&bytes);
            let start: String = raw
                .chars()
                .filter(|ch| !ch.is_control())
                .take(MAX_ERROR_CHARS)
                .collect();
            return Err(logged(
                of_answer(status),
                self.name,
                format!("{status}: {start}"),
            ));
        }
        serde_json::from_slice(&bytes)
            .map_err(|error| logged(AiFault::Unreadable, self.name, error))
    }
}

pub async fn complete(
    settings: &StoredAiSettings,
    key: Option<&str>,
    system: &str,
    messages: &[LlmMessage],
    tools: &[ToolSpec],
) -> Result<LlmReply, AiFault> {
    let service = Service::of(settings)?;
    let model = validate_model(&settings.model)
        .map_err(|error| logged(AiFault::ModelUnknown, service.name, error))?;
    let ctx = CallCtx {
        service,
        key,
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

async fn call_ollama(ctx: &CallCtx<'_>) -> Result<LlmReply, AiFault> {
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
    let mut req = ctx.service.request(Method::POST, "/api/chat")?.json(&body);
    if let Some(token) = ctx.key {
        req = req.bearer_auth(token);
    }
    let parsed = ctx.service.answer(req, MAX_COMPLETION_BYTES).await?;
    let msg = &parsed["message"];
    Ok(LlmReply {
        text: msg["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls: parse_calls(&msg["tool_calls"]),
    })
}

pub(crate) fn parse_calls(value: &Value) -> Vec<LlmToolCall> {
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

async fn call_openai(ctx: &CallCtx<'_>) -> Result<LlmReply, AiFault> {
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
        .service
        .request(Method::POST, "/chat/completions")?
        .json(&body);
    if let Some(token) = ctx.key {
        req = req.bearer_auth(token);
    }
    let parsed = ctx.service.answer(req, MAX_COMPLETION_BYTES).await?;
    let msg = &parsed["choices"][0]["message"];
    Ok(LlmReply {
        text: msg["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls: parse_calls(&msg["tool_calls"]),
    })
}

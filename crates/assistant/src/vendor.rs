use serde_json::{Value, json};

use crate::providers::{
    CallCtx, LlmMessage, LlmReply, LlmToolCall, MAX_COMPLETION_BYTES, send_json_capped,
};

pub(crate) async fn call_anthropic(ctx: &CallCtx<'_>) -> Result<LlmReply, String> {
    let token = ctx
        .key
        .ok_or_else(|| "Anthropic API key is missing".to_owned())?;
    let wire: Vec<Value> = ctx.messages.iter().map(anthropic_message).collect();
    let specs: Vec<Value> = ctx
        .tools
        .iter()
        .map(
            |t| json!({"name": t.name, "description": t.description, "input_schema": t.parameters}),
        )
        .collect();
    let body = json!({
        "model": ctx.model,
        "max_tokens": 2048,
        "system": ctx.system,
        "messages": wire,
        "tools": specs,
    });
    let req = ctx
        .client
        .request(reqwest::Method::POST, &format!("{}/v1/messages", ctx.base))
        .map_err(|error| error.to_string())?
        .header("x-api-key", token)
        .header("anthropic-version", "2023-06-01")
        .json(&body);
    let parsed = send_json_capped(req, MAX_COMPLETION_BYTES, "Anthropic").await?;
    Ok(parse_anthropic_reply(&parsed))
}

fn anthropic_message(msg: &LlmMessage) -> Value {
    if msg.role == "tool" {
        return json!({
            "role": "user",
            "content": [{
                "type": "tool_result",
                "tool_use_id": msg.tool_call_id.as_deref().unwrap_or("call_0"),
                "content": msg.content,
            }]
        });
    }
    if !msg.tool_calls.is_empty() {
        let mut blocks = Vec::new();
        if !msg.content.is_empty() {
            blocks.push(json!({"type": "text", "text": msg.content}));
        }
        for tc in &msg.tool_calls {
            blocks.push(json!({
                "type": "tool_use",
                "id": tc.id,
                "name": tc.name,
                "input": tc.arguments,
            }));
        }
        return json!({"role": "assistant", "content": blocks});
    }
    json!({"role": msg.role, "content": msg.content})
}

fn parse_anthropic_reply(parsed: &Value) -> LlmReply {
    let mut text = String::new();
    let mut tool_calls = Vec::new();
    if let Some(blocks) = parsed["content"].as_array() {
        for block in blocks {
            match block["type"].as_str() {
                Some("text") => {
                    if let Some(t) = block["text"].as_str() {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(t);
                    }
                }
                Some("tool_use") => {
                    if let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) {
                        tool_calls.push(LlmToolCall {
                            id: id.to_owned(),
                            name: name.to_owned(),
                            arguments: block["input"].clone(),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    LlmReply { text, tool_calls }
}

pub(crate) async fn call_gemini(ctx: &CallCtx<'_>) -> Result<LlmReply, String> {
    let token = ctx
        .key
        .ok_or_else(|| "Gemini API key is missing".to_owned())?;
    let contents: Vec<Value> = ctx.messages.iter().map(gemini_content).collect();
    let declarations: Vec<Value> = ctx
        .tools
        .iter()
        .map(|t| json!({"name": t.name, "description": t.description, "parameters": t.parameters}))
        .collect();
    let body = json!({
        "systemInstruction": {"parts": [{"text": ctx.system}]},
        "contents": contents,
        "tools": [{"functionDeclarations": declarations}],
    });
    let req = ctx
        .client
        .request(
            reqwest::Method::POST,
            &format!("{}/v1beta/models/{}:generateContent", ctx.base, ctx.model),
        )
        .map_err(|error| error.to_string())?
        .header("x-goog-api-key", token)
        .json(&body);
    let parsed = send_json_capped(req, MAX_COMPLETION_BYTES, "Gemini").await?;
    Ok(parse_gemini_reply(&parsed))
}

fn gemini_content(msg: &LlmMessage) -> Value {
    if msg.role == "tool" {
        return json!({
            "role": "user",
            "parts": [{
                "functionResponse": {
                    "name": msg.tool_name.as_deref().unwrap_or("tool"),
                    "response": {"result": msg.content},
                }
            }]
        });
    }
    let role = if msg.role == "assistant" {
        "model"
    } else {
        "user"
    };
    let mut parts = Vec::new();
    if !msg.content.is_empty() {
        parts.push(json!({"text": msg.content}));
    }
    for tc in &msg.tool_calls {
        parts.push(json!({"functionCall": {"name": tc.name, "args": tc.arguments}}));
    }
    json!({"role": role, "parts": parts})
}

fn parse_gemini_reply(parsed: &Value) -> LlmReply {
    let mut text = String::new();
    let mut tool_calls = Vec::new();
    if let Some(parts) = parsed["candidates"][0]["content"]["parts"].as_array() {
        for (idx, part) in parts.iter().enumerate() {
            if let Some(t) = part["text"].as_str() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(t);
            }
            if let Some(call) = part.get("functionCall")
                && let Some(name) = call["name"].as_str()
            {
                tool_calls.push(LlmToolCall {
                    id: format!("gemini_{idx}"),
                    name: name.to_owned(),
                    arguments: call["args"].clone(),
                });
            }
        }
    }
    LlmReply { text, tool_calls }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{parse_anthropic_reply, parse_gemini_reply};
    use crate::providers::parse_calls;

    #[test]
    fn every_provider_asks_for_a_tool_in_its_own_way_and_means_the_same() {
        let wanted = json!({"query": "heron"});
        let openai = parse_calls(&json!([
            {"id": "1", "function": {"name": "search_suite", "arguments": wanted.to_string()}}
        ]));
        let ollama = parse_calls(&json!([
            {"function": {"name": "search_suite", "arguments": wanted}}
        ]));
        let anthropic = parse_anthropic_reply(&json!({"content": [
            {"type": "text", "text": "I look."},
            {"type": "tool_use", "id": "1", "name": "search_suite", "input": wanted},
        ]}));
        let gemini = parse_gemini_reply(&json!({"candidates": [{"content": {"parts": [
            {"text": "I look."},
            {"functionCall": {"name": "search_suite", "args": wanted}},
        ]}}]}));

        assert_eq!(
            (anthropic.text.as_str(), gemini.text.as_str()),
            ("I look.", "I look.")
        );
        for calls in [openai, ollama, anthropic.tool_calls, gemini.tool_calls] {
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].name, "search_suite");
            assert_eq!(calls[0].arguments, wanted);
        }
    }
}

use acloud_api::{AiBlockActionRequest, AiBlockActionResponse};
use acloud_core::access::{TargetKind, decide};
use acloud_core::files::Put;
use bytes::Bytes;
use futures_util::stream;
use serde_json::{Value, json};

use crate::ai::tools::ToolEnv;

pub async fn run(
    env: &ToolEnv<'_>,
    request: &AiBlockActionRequest,
) -> Result<AiBlockActionResponse, String> {
    match request.action.as_str() {
        "export_drive_csv" => export_drive_csv(env, &request.payload).await,
        "export_wiki_page" => export_wiki_page(env, &request.payload).await,
        other => Err(format!("unsupported block action `{other}`")),
    }
}

fn csv_escape(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

fn sanitize_filename(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '-'
            }
        })
        .take(64)
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        "ai-export".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn build_csv(payload: &Value) -> String {
    let mut lines = Vec::new();
    if let Some(cols) = payload["columns"].as_array() {
        let header: Vec<String> = cols
            .iter()
            .map(|c| csv_escape(c.as_str().unwrap_or("")))
            .collect();
        if !header.is_empty() {
            lines.push(header.join(","));
        }
    }
    if let Some(rows) = payload["rows"].as_array() {
        for row in rows {
            if let Some(cells) = row.as_array() {
                let line: Vec<String> = cells
                    .iter()
                    .map(|c| csv_escape(c.as_str().unwrap_or("")))
                    .collect();
                lines.push(line.join(","));
            }
        }
    }
    if lines.is_empty()
        && let (Some(labels), Some(series)) =
            (payload["labels"].as_array(), payload["series"].as_array())
    {
        let mut header = vec!["Label".to_owned()];
        for s in series {
            header.push(csv_escape(s["name"].as_str().unwrap_or("Value")));
        }
        lines.push(header.join(","));
        for (idx, label) in labels.iter().enumerate() {
            let mut row = vec![csv_escape(label.as_str().unwrap_or(""))];
            for s in series {
                let val = s["values"]
                    .as_array()
                    .and_then(|vals| vals.get(idx))
                    .and_then(Value::as_f64)
                    .map_or_else(String::new, |n| n.to_string());
                row.push(val);
            }
            lines.push(row.join(","));
        }
    }
    lines.join("\n")
}

async fn export_drive_csv(
    env: &ToolEnv<'_>,
    payload: &Value,
) -> Result<AiBlockActionResponse, String> {
    if !decide(env.snapshot, env.trust, TargetKind::App, "files").is_allowed() {
        return Err("Drive is restricted in your current network zone".to_owned());
    }
    let title = payload["title"].as_str().unwrap_or("ai-export");
    let filename = format!("{}.csv", sanitize_filename(title));
    let csv = build_csv(payload);
    let root = env
        .cloud
        .files
        .root(env.account.user.id)
        .await
        .map_err(|e| e.to_string())?;
    let chunks = stream::iter([Ok::<_, std::io::Error>(Bytes::from(csv.into_bytes()))]);
    let blob = env
        .cloud
        .files
        .blobs()
        .store(chunks, None)
        .await
        .map_err(|e| e.to_string())?;
    let written = env
        .cloud
        .files
        .put(env.account.user.id, Put::new(root.node.id, &filename, blob))
        .await
        .map_err(|e| e.to_string())?;
    Ok(AiBlockActionResponse {
        ok: true,
        message: format!("In Drive gespeichert: {filename}"),
        href: Some(format!("/files?select={}", written.entry.node.id)),
        data: json!({"fileId": written.entry.node.id, "name": filename}),
    })
}

async fn export_wiki_page(
    env: &ToolEnv<'_>,
    payload: &Value,
) -> Result<AiBlockActionResponse, String> {
    if !decide(env.snapshot, env.trust, TargetKind::App, "wiki").is_allowed() {
        return Err("Wiki is restricted in your current network zone".to_owned());
    }
    let title = payload["title"].as_str().unwrap_or("AI Export");
    let spaces = env
        .cloud
        .wiki
        .spaces(env.account.user.id, "", false)
        .await
        .map_err(|e| e.to_string())?;
    let space = spaces
        .first()
        .ok_or_else(|| "no editable wiki space found".to_owned())?;
    let csv = build_csv(payload);
    let body = payload["diagramSource"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map_or(csv, str::to_owned);
    let content = json!({
        "type": "doc",
        "content": [
            {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": title}]},
            {"type": "codeBlock", "content": [{"type": "text", "text": body}]}
        ]
    });
    let page_id = env
        .cloud
        .wiki
        .create_page(env.account.user.id, space.id, None, title, None, "")
        .await
        .map_err(|e| e.to_string())?;
    let _ = env
        .cloud
        .wiki
        .save_draft(env.account.user.id, page_id, title, &content)
        .await
        .map_err(|e| e.to_string())?;
    Ok(AiBlockActionResponse {
        ok: true,
        message: format!("Wiki-Seite „{title}“ erstellt"),
        href: Some(format!("/wiki/pages/{page_id}")),
        data: json!({"pageId": page_id, "spaceId": space.id}),
    })
}

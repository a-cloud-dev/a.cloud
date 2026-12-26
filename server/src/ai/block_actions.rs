use acloud_api::{AiBlockActionRequest, AiBlockActionResponse};
use acloud_base::{Ctx, only};
use acloud_core::Cloud;
use acloud_rights::zones::{TargetKind, decide};
use acloud_files::{Clash, Condition, Put, To, Which, Written, find, put};
use bytes::Bytes;
use futures_util::stream;
use serde_json::{Value, json};

use crate::ai::tools::ToolEnv;

pub async fn run(
    env: &ToolEnv<'_>,
    by: &Ctx<'_>,
    request: &AiBlockActionRequest,
) -> Result<AiBlockActionResponse, String> {
    match request.action.as_str() {
        "export_drive_csv" => export_drive_csv(env, by, &request.payload).await,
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

async fn save_at_home(
    cloud: &Cloud,
    by: &Ctx<'_>,
    name: &str,
    text: String,
) -> acloud_base::Result<Written> {
    let chunks = stream::iter([Ok::<_, std::io::Error>(Bytes::from(text))]);
    let (blob, ()) = cloud.blobs.store(chunks, None, ()).await?;
    let mut tx = cloud.base.begin();
    let home = only(find(tx.conn().await?, by, Which::Path(&[])).await?)?;
    let export = Put {
        to: To::Folder {
            id: home.node.id,
            name,
            clash: Clash::Reuse,
        },
        blob: &blob,
        mtime: None,
        checksum: None,
        condition: Condition::None,
        draft: None,
    };
    let written = put(&mut tx, by, &export).await?;
    tx.commit().await?;
    Ok(written)
}

async fn export_drive_csv(
    env: &ToolEnv<'_>,
    by: &Ctx<'_>,
    payload: &Value,
) -> Result<AiBlockActionResponse, String> {
    if !decide(env.snapshot, env.trust, TargetKind::App, "files").is_allowed() {
        return Err("Drive is restricted in your current network zone".to_owned());
    }
    let title = payload["title"].as_str().unwrap_or("ai-export");
    let filename = format!("{}.csv", sanitize_filename(title));
    let written = save_at_home(env.cloud, by, &filename, build_csv(payload))
        .await
        .map_err(|e| e.to_string())?;
    Ok(AiBlockActionResponse {
        ok: true,
        message: format!("In Drive gespeichert: {filename}"),
        href: Some(format!("/files?select={}", written.entry.node.id)),
        data: json!({"fileId": written.entry.node.id, "name": filename}),
    })
}

use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

use crate::args::Args;
use crate::ctx::{Ctx, describe};
use crate::outcome::{Done, Outcome, Refused};
use crate::untrusted;

const DEFAULT_READ: i64 = 16 * 1024;
const MAX_READ: i64 = 64 * 1024;
const MAX_ITEMS: i64 = 200;
const MAX_SEARCH: i64 = 50;

fn is_text(mime: &str, name: &str) -> bool {
    let by_name = [
        "md", "txt", "csv", "json", "yaml", "yml", "xml", "toml", "log", "ini", "html", "css",
        "js", "ts", "rs", "py", "sql",
    ]
    .iter()
    .any(|extension| {
        name.to_ascii_lowercase()
            .ends_with(&format!(".{extension}"))
    });
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/json" | "application/xml" | "application/yaml" | "application/x-yaml"
        )
        || by_name
}

fn listing(entries: &[Value], note: &str) -> Value {
    json!({"untrusted_names": note, "items": entries})
}

pub async fn search(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let query = args.text("query")?;
    let limit = args.opt_int("limit")?.unwrap_or(20).clamp(1, MAX_SEARCH);
    let found = ctx.cloud.files.search(ctx.user(), query, 200).await?;
    let mut items = Vec::new();
    for entry in found {
        if items.len() >= usize::try_from(limit).unwrap_or(0) {
            break;
        }
        if ctx.cloud.agents.allows(ctx.session, entry.node.id).await? {
            items.push(describe(&entry));
        }
    }
    Ok(Done {
        text: format!("{} matches. {}", items.len(), untrusted::names_note()),
        data: listing(&items, untrusted::names_note()),
        audit: format!("query of {} characters", query.chars().count()),
    })
}

pub async fn list_folder(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let entries = match args.opt_int("folder_id")? {
        Some(id) => {
            let folder = ctx.entry(id).await?;
            if !folder.node.is_dir {
                return Err(Refused::Invalid("that is a file, not a folder".to_owned()));
            }
            ctx.cloud.files.children(ctx.user(), id).await?
        }
        None => {
            let mut roots = Vec::new();
            for id in ctx.cloud.agents.roots(ctx.session).await? {
                if let Ok(entry) = ctx.entry(id).await {
                    roots.push(entry);
                }
            }
            roots
        }
    };
    let items: Vec<Value> = entries
        .iter()
        .take(usize::try_from(MAX_ITEMS).unwrap_or(200))
        .map(describe)
        .collect();
    Ok(Done {
        text: format!("{} items. {}", items.len(), untrusted::names_note()),
        data: listing(&items, untrusted::names_note()),
        audit: format!("folder {}", args.opt_int("folder_id")?.unwrap_or(0)),
    })
}

pub async fn read_text(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let id = args.int("file_id")?;
    let limit = args
        .opt_int("max_bytes")?
        .unwrap_or(DEFAULT_READ)
        .clamp(1, MAX_READ);
    let entry = ctx.entry(id).await?;
    let blob = match (&entry.node.blob, entry.node.is_dir) {
        (Some(blob), false) => blob.clone(),
        _ => return Err(Refused::Invalid("that is a folder, not a file".to_owned())),
    };
    if !is_text(&entry.node.mime, &entry.name) {
        return Err(Refused::Invalid("only text files can be read".to_owned()));
    }
    let file = ctx.cloud.files.blobs().file(&blob).await?;
    let mut bytes = Vec::new();
    file.take(u64::try_from(limit).unwrap_or(0) + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| Refused::Failed("the file could not be read".to_owned()))?;
    let is_truncated = i64::try_from(bytes.len()).unwrap_or(i64::MAX) > limit;
    bytes.truncate(usize::try_from(limit).unwrap_or(0));
    let content = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Done {
        text: untrusted::wrap(&entry.name, id, is_truncated, &content),
        data: json!({"untrusted": true, "file_id": id, "name": entry.name, "truncated": is_truncated, "bytes": bytes.len(), "content": content}),
        audit: format!("file {id}, {} bytes", bytes.len()),
    })
}

pub async fn activity(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let limit = args.opt_int("limit")?.unwrap_or(20).clamp(1, MAX_SEARCH);
    let recent = ctx.cloud.files.recent(ctx.user(), 500).await?;
    let mut items = Vec::new();
    for entry in recent {
        if items.len() >= usize::try_from(limit).unwrap_or(0) {
            break;
        }
        if ctx.cloud.agents.allows(ctx.session, entry.node.id).await? {
            items.push(describe(&entry));
        }
    }
    Ok(Done {
        text: format!(
            "{} recently changed files. {}",
            items.len(),
            untrusted::names_note()
        ),
        data: listing(&items, untrusted::names_note()),
        audit: format!("limit {limit}"),
    })
}

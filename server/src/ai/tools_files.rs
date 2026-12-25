use acloud_api::{AiBlock, AiEntityCard, AiImageAttachment};
use acloud_core::search::{Kind, Mode, Patience, Request};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::ai::tools::{ToolEnv, ToolOutcome};

pub async fn search_suite(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let query = args["query"].as_str().unwrap_or("").trim();
    let limit = usize::try_from(args["limit"].as_i64().unwrap_or(12).clamp(1, 25)).unwrap_or(12);
    let kinds = args["kind"]
        .as_str()
        .and_then(Kind::parse)
        .map_or_else(Vec::new, |k| vec![k]);
    let answer = env
        .cloud
        .search
        .search_in_trust(
            &Request {
                user: env.account.user.id,
                query: query.to_owned(),
                kinds,
                mode: Mode::Full,
                patience: Patience::Longer,
                limit,
                offset: 0,
                after: None,
                before: None,
                within: None,
                now: acloud_core::secret::unix_now(),
            },
            env.snapshot,
            env.trust,
        )
        .await
        .map_err(|e| e.to_string())?;
    let mut hits = Vec::new();
    let mut blocks = Vec::new();
    for hit in answer.groups.into_iter().flat_map(|g| g.hits).take(limit) {
        hits.push(
            json!({"kind": hit.kind.name(), "id": hit.id, "title": hit.title, "path": hit.path}),
        );
        if blocks.len() < 5 {
            blocks.push(AiBlock::Entity(AiEntityCard {
                entity_kind: hit.kind.name().to_owned(),
                id: hit.id.to_string(),
                title: hit.title,
                subtitle: (!hit.path.is_empty()).then_some(hit.path.clone()),
                status: None,
                tone: None,
                href: Some(hit_href(hit.kind, hit.id, &hit.path)),
                meta: Vec::new(),
                actions: Vec::new(),
            }));
        }
    }
    Ok(ToolOutcome {
        summary: format!("{} Treffer für „{query}“", hits.len()),
        content: serde_json::to_string(&hits).unwrap_or_default(),
        images: Vec::new(),
        blocks,
    })
}

fn hit_href(kind: Kind, id: i64, path: &str) -> String {
    match kind {
        Kind::File => format!("/files?select={id}"),
        Kind::Plugin => path.to_owned(),
        _ => "/search/results".to_owned(),
    }
}

pub async fn find_photos(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let query = args["query"].as_str().unwrap_or("");
    let limit = usize::try_from(args["limit"].as_i64().unwrap_or(10).clamp(1, 20)).unwrap_or(10);
    let found = env
        .cloud
        .files
        .search(env.account.user.id, query, 150)
        .await
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut images = Vec::new();
    for entry in found {
        if items.len() >= limit {
            break;
        }
        if entry.node.is_dir || !entry.node.mime.starts_with("image/") {
            continue;
        }
        items.push(json!({"id": entry.node.id, "name": entry.name, "mime": entry.node.mime, "size": entry.node.size}));
        if images.len() < 3
            && entry.node.size <= 512 * 1024
            && let Some(blob) = entry.node.blob.as_deref()
            && let Ok(path) = env.cloud.files.blobs().path(blob)
            && let Ok(bytes) = tokio::fs::read(path).await
        {
            images.push(AiImageAttachment {
                label: entry.name.clone(),
                data_url: format!("data:{};base64,{}", entry.node.mime, STANDARD.encode(bytes)),
            });
        }
    }
    Ok(ToolOutcome {
        summary: format!("{} Fotos gefunden", items.len()),
        content: serde_json::to_string(&items).unwrap_or_default(),
        images,
        blocks: Vec::new(),
    })
}

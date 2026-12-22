use acloud_api::{AiBlock, AiEntityCard, AiImageAttachment, AiMetaPair};
use acloud_core::files::Put;
use acloud_core::search::{Kind, Mode, Request};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::stream;
use serde_json::{Value, json};

use crate::ai::pptx;
use crate::ai::tools::{ToolEnv, ToolOutcome};

const MAX_OFFICE_BYTES: i64 = 25 * 1024 * 1024;
const MAX_IMAGE_BYTES: i64 = 10 * 1024 * 1024;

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
        Kind::Wiki => format!("/wiki/pages/{id}"),
        Kind::Issue => "/projects".to_owned(),
        Kind::Mail => "/mail".to_owned(),
        Kind::Chat => format!("/chat/hit/{id}"),
        Kind::Event => "/calendar".to_owned(),
        Kind::Contact | Kind::Person => "/contacts".to_owned(),
        Kind::Plugin => path.to_owned(),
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

async fn read_file_bytes(
    env: &ToolEnv<'_>,
    file_id: i64,
    max_bytes: i64,
) -> Result<(acloud_core::files::Entry, Vec<u8>), String> {
    let entry = env
        .cloud
        .files
        .find(env.account.user.id, file_id)
        .await
        .map_err(|e| e.to_string())?;
    if entry.node.size > max_bytes {
        return Err("file exceeds maximum allowed size".to_owned());
    }
    let blob = entry
        .node
        .blob
        .as_deref()
        .filter(|_| !entry.node.is_dir)
        .ok_or_else(|| "target is not a readable file".to_owned())?;
    let path = env
        .cloud
        .files
        .blobs()
        .path(blob)
        .map_err(|e| e.to_string())?;
    let bytes = tokio::fs::read(path).await.map_err(|e| e.to_string())?;
    Ok((entry, bytes))
}

pub async fn inspect_office(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let file_id = args["file_id"].as_i64().ok_or("missing file_id")?;
    let (entry, bytes) = read_file_bytes(env, file_id, MAX_OFFICE_BYTES).await?;
    let kind = pptx::detect_kind(&entry.name, &entry.node.mime)
        .ok_or_else(|| "unsupported office format".to_owned())?;
    let info = tokio::task::spawn_blocking(move || pptx::inspect_office(kind, bytes))
        .await
        .map_err(|e| e.to_string())??;
    Ok(ToolOutcome {
        summary: format!("{} analysiert", entry.name),
        content: info.to_string(),
        images: Vec::new(),
        blocks: vec![AiBlock::Entity(AiEntityCard {
            entity_kind: "file".to_owned(),
            id: entry.node.id.to_string(),
            title: entry.name.clone(),
            subtitle: Some(entry.node.mime.clone()),
            status: Some("Office".to_owned()),
            tone: Some("neutral".to_owned()),
            href: Some(format!("/office/{}", entry.node.id)),
            meta: vec![AiMetaPair {
                label: "Größe".to_owned(),
                value: format!("{} KB", (entry.node.size / 1024).max(1)),
            }],
            actions: Vec::new(),
        })],
    })
}

pub async fn render_slide(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let file_id = args["file_id"].as_i64().ok_or("missing file_id")?;
    let slide = usize::try_from(args["slide_number"].as_i64().unwrap_or(1).max(1)).unwrap_or(1);
    let (entry, bytes) = read_file_bytes(env, file_id, MAX_OFFICE_BYTES).await?;
    let svg_url = tokio::task::spawn_blocking(move || pptx::render_slide_svg(bytes, slide))
        .await
        .map_err(|e| e.to_string())??;
    Ok(ToolOutcome {
        summary: format!("Vorschau Folie {slide} von {}", entry.name),
        content: json!({"file": entry.name, "slideNumber": slide, "previewRendered": true})
            .to_string(),
        images: vec![AiImageAttachment {
            label: format!("{} · Folie {slide}", entry.name),
            data_url: svg_url,
        }],
        blocks: Vec::new(),
    })
}

async fn embed_and_store(
    env: &ToolEnv<'_>,
    deck_entry: &acloud_core::files::Entry,
    deck_bytes: Vec<u8>,
    img_bytes: Vec<u8>,
    mime: String,
    slide: usize,
    caption: Option<String>,
) -> Result<Option<String>, String> {
    let parent_id = deck_entry
        .node
        .parent_id
        .ok_or_else(|| "presentation has no parent folder".to_owned())?;
    let (updated, preview) = tokio::task::spawn_blocking(move || {
        let updated =
            pptx::embed_image_in_pptx(deck_bytes, slide, img_bytes, &mime, caption.as_deref())?;
        let preview = pptx::render_slide_svg(updated.clone(), slide).ok();
        Ok::<_, String>((updated, preview))
    })
    .await
    .map_err(|e| e.to_string())??;
    let chunks = stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(updated))]);
    let blob = env
        .cloud
        .files
        .blobs()
        .store(chunks, None)
        .await
        .map_err(|e| e.to_string())?;
    env.cloud
        .files
        .put(
            env.account.user.id,
            Put::new(parent_id, &deck_entry.name, blob),
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(preview)
}

pub async fn add_slide_image(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let file_id = args["file_id"].as_i64().ok_or("missing file_id")?;
    let image_id = args["image_file_id"]
        .as_i64()
        .ok_or("missing image_file_id")?;
    let slide = usize::try_from(args["slide_number"].as_i64().unwrap_or(1).max(1)).unwrap_or(1);
    let caption = args["caption"].as_str().map(str::to_owned);
    let ((deck_entry, deck_bytes), (img_entry, img_bytes)) = tokio::try_join!(
        read_file_bytes(env, file_id, MAX_OFFICE_BYTES),
        read_file_bytes(env, image_id, MAX_IMAGE_BYTES),
    )?;
    if !img_entry.node.mime.starts_with("image/") {
        return Err("selected file is not an image".to_owned());
    }
    let preview = embed_and_store(
        env,
        &deck_entry,
        deck_bytes,
        img_bytes,
        img_entry.node.mime.clone(),
        slide,
        caption,
    )
    .await?;
    let images = preview
        .map(|data_url| {
            vec![AiImageAttachment {
                label: format!("{} · Folie {slide}", deck_entry.name),
                data_url,
            }]
        })
        .unwrap_or_default();
    Ok(ToolOutcome {
        summary: format!(
            "{} auf Folie {slide} von {} eingefügt",
            img_entry.name, deck_entry.name
        ),
        content:
            json!({"ok": true, "fileId": file_id, "slideNumber": slide, "image": img_entry.name})
                .to_string(),
        images,
        blocks: vec![AiBlock::Entity(AiEntityCard {
            entity_kind: "file".to_owned(),
            id: file_id.to_string(),
            title: deck_entry.name.clone(),
            subtitle: Some(format!("Folie {slide} aktualisiert")),
            status: Some("Gespeichert".to_owned()),
            tone: Some("success".to_owned()),
            href: Some(format!("/office/{file_id}")),
            meta: Vec::new(),
            actions: Vec::new(),
        })],
    })
}

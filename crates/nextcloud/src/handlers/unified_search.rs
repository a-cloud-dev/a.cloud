use acloud_base::{Ask, Ctx, Cursor, Page, Place};
use acloud_core::Cloud;
use acloud_files::{Entry, Of, Search, View, Within, list};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::dav::{entry_path, has_preview, trails};
use crate::errors::refused;
use crate::guard::Client;
use crate::ocs::Ocs;

const FILES: &str = "files";
const FEW: i64 = 5;
const MOST: i64 = 25;
const PREVIEW_SIDE: u32 = 256;

#[laravel::query]
pub struct Sought {
    #[default]
    term: String,
    limit: Option<i64>,
    cursor: Option<String>,
}

async fn name(cloud: &Cloud, person: i64) -> acloud_base::Result<&'static str> {
    Ok(match cloud.profiles.language(person).await?.as_str() {
        "de" => "Dateien",
        _ => "Files",
    })
}

pub async fn providers(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    Ok(ocs.ok(json!([{
        "id": FILES,
        "appId": FILES,
        "name": name(&cloud, client.user.id).await?,
        "icon": "",
        "order": 5,
        "isExternalProvider": false,
        "triggers": [FILES],
        "filters": {"term": "string"},
        "inAppSearch": false,
    }])))
}

pub async fn show(
    ocs: Ocs,
    Authenticated(client): Authenticated<Client>,
    Params(provider): Params<String>,
    Query(sought): Query<Sought>,
    cloud: Inject<Cloud>,
) -> laravel::Result<Response> {
    if provider != FILES {
        return Ok(ocs.failure(400, "Unknown search provider"));
    }
    let term = sought.term.trim();
    if term.is_empty() {
        return Ok(ocs.failure(400, "No valid filters provided"));
    }
    let ask = Ask {
        from: from(sought.cursor.as_deref()),
        limit: u16::try_from(sought.limit.unwrap_or(FEW).clamp(1, MOST)).unwrap_or(1),
        has_total: false,
    };
    let (entries, next) = found(&cloud, client.user.id, term, &ask)
        .await
        .map_err(refused)?;

    Ok(ocs.ok(json!({
        "name": name(&cloud, client.user.id).await?,
        "isPaginated": next.is_some(),
        "entries": entries,
        "cursor": next,
    })))
}

fn from(cursor: Option<&str>) -> Place {
    match cursor.and_then(|text| text.parse::<u32>().ok()) {
        None | Some(0) => Place::Start,
        Some(count) => Place::After(Cursor(count.to_string())),
    }
}

async fn found(
    cloud: &Cloud,
    person: i64,
    text: &str,
    ask: &Ask,
) -> acloud_base::Result<(Vec<Value>, Option<u32>)> {
    let search = Search {
        text,
        within: Within::Everything,
        is_dir: None,
        types: &[],
    };
    let ctx = Ctx::person(person, &cloud.iam);
    let mut c = cloud.base.connection().await?;
    let of = Of::Matching(&search);
    let page: Page<Entry> = list(&mut c, &ctx, of, &View::default(), ask).await?;
    let trails = trails(&mut c, &ctx, &page.items).await?;
    let entries = page
        .items
        .iter()
        .map(|entry| shown(entry, &entry_path(&trails, entry)))
        .collect();
    let next = page.next.and_then(|Cursor(count)| count.parse().ok());
    Ok((entries, next))
}

fn shown(entry: &Entry, path: &[String]) -> Value {
    let node = &entry.node;
    let url = laravel::config().app.url.trim_end_matches('/').to_owned();
    let thumbnail = if has_preview(entry) {
        let side = PREVIEW_SIDE;
        format!(
            "{url}/index.php/core/preview?fileId={}&x={side}&y={side}",
            node.id
        )
    } else {
        String::new()
    };
    let above = path.split_last().map_or(&[][..], |(_, above)| above);
    json!({
        "thumbnailUrl": thumbnail,
        "title": entry.name,
        "subline": above.join("/"),
        "resourceUrl": format!("{url}{}", page_of(entry)),
        "icon": if node.is_dir { "icon-folder" } else { "icon-file" },
        "rounded": false,
        "attributes": {
            "fileId": node.id.to_string(),
            "path": format!("/{}", path.join("/")),
        },
    })
}

fn page_of(entry: &Entry) -> String {
    let node = &entry.node;
    match node.parent_id {
        _ if node.is_dir => format!("/files/folders/{}", node.id),
        Some(parent) if !entry.is_mount => format!("/files/folders/{parent}?select={}", node.id),
        _ => "/files/shared".to_owned(),
    }
}

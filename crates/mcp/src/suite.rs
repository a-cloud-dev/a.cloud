use acloud_search::{Among, Kind, Mode, Patience, Query};
use serde_json::json;

use crate::args::Args;
use crate::ctx::{Ctx, describe};
use crate::outcome::{Done, Outcome};
use crate::untrusted;

const MAX_SUITE_HITS: usize = 30;
const MAX_PHOTOS: usize = 25;
const SEARCHED: [Kind; 2] = [Kind::File, Kind::Person];

pub async fn search_suite(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let query = args.text("query")?;
    let limit = usize::try_from(args.opt_int("limit")?.unwrap_or(15).clamp(1, 30))
        .unwrap_or(MAX_SUITE_HITS);
    let kinds = args
        .opt_text("kind")?
        .and_then(Kind::parse)
        .map_or_else(Vec::new, |k| vec![k]);
    let asked = Query {
        text: query.to_owned(),
        kinds,
        mode: Mode::Full,
        patience: Patience::Longer,
        limit: limit.saturating_mul(2),
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: acloud_base::secret::unix_now(),
    };
    let person = acloud_base::Ctx::person(ctx.user(), &ctx.cloud.iam);
    let search = &ctx.cloud.search;
    let answer = search.find(&person, &Among::of(&SEARCHED), &asked).await?;
    let mut hits = Vec::with_capacity(limit);
    for hit in answer.groups.into_iter().flat_map(|g| g.hits) {
        if hits.len() >= limit {
            break;
        }
        if hit.kind == Kind::File && !ctx.cloud.agents.allows(ctx.session, hit.id).await? {
            continue;
        }
        let snippet = hit
            .snippet
            .map(|s| untrusted::wrap(&hit.title, hit.id, false, &s.text));
        hits.push(json!({
            "kind": hit.kind.name(),
            "id": hit.id,
            "title": hit.title,
            "path": hit.path,
            "snippet": snippet,
        }));
    }
    Ok(Done {
        text: format!("{} suite matches. {}", hits.len(), untrusted::names_note()),
        data: json!({"items": hits}),
        audit: format!("suite search ({} chars)", query.chars().count()),
    })
}

pub async fn find_photos(ctx: &Ctx<'_>, args: &Args<'_>) -> Outcome {
    let query = args.opt_text("query")?.unwrap_or("");
    let limit =
        usize::try_from(args.opt_int("limit")?.unwrap_or(15).clamp(1, 25)).unwrap_or(MAX_PHOTOS);
    let found = ctx.cloud.files.search(ctx.user(), query, 200).await?;
    let mut photos = Vec::new();
    for entry in found {
        if photos.len() >= limit {
            break;
        }
        if !entry.node.is_dir
            && entry.node.mime.starts_with("image/")
            && ctx.cloud.agents.allows(ctx.session, entry.node.id).await?
        {
            photos.push(describe(&entry));
        }
    }
    Ok(Done {
        text: format!("{} photos found. {}", photos.len(), untrusted::names_note()),
        data: json!({"items": photos}),
        audit: format!("photo search ({} hits)", photos.len()),
    })
}

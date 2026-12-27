use acloud_rights::zones::Origin;
use acloud_search::{Kind, Mode, Patience, Query};
use serde_json::{Value, json};

use crate::args::Args;
use crate::caller::{Caller, Who, describe};
use crate::outcome::{Done, Outcome};
use crate::untrusted;

fn usual(who: Who<'_>) -> Vec<Kind> {
    match who {
        Who::Key(_) => vec![Kind::File, Kind::Person],
        Who::Person(_) => Vec::new(),
    }
}

pub async fn search_suite(caller: &Caller<'_>, args: &Args<'_>) -> Outcome {
    let query = args.text("query")?;
    let limit = usize::from(args.limit(15, 30)?);
    let kinds = args
        .opt_text("kind")?
        .and_then(Kind::parse)
        .map_or_else(|| usual(caller.who), |k| vec![k]);
    let asked = Query {
        text: query.to_owned(),
        kinds,
        mode: Mode::Full,
        patience: Patience::Longer,
        limit,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: acloud_base::secret::unix_now(),
    };
    let zones = caller.cloud.access.snapshot().await?;
    let lowest = Origin::default().trust(&zones);
    let place = (&*zones, caller.trust.unwrap_or(&lowest));
    let answer = caller
        .cloud
        .find_in_trust(&caller.acting(), &asked, place)
        .await?;
    let mut hits = Vec::with_capacity(limit);
    for hit in answer.groups.into_iter().flat_map(|g| g.hits).take(limit) {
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
        pictures: Vec::new(),
    })
}

pub async fn find_photos(caller: &Caller<'_>, args: &Args<'_>) -> Outcome {
    let query = args.opt_text("query")?.unwrap_or("");
    let limit = args.limit(15, 25)?;
    let found = caller
        .found((query, &["image/*".to_owned()]), limit)
        .await?;
    let photos: Vec<Value> = found.iter().map(describe).collect();
    Ok(Done {
        text: format!("{} photos found. {}", photos.len(), untrusted::names_note()),
        data: json!({"items": photos}),
        audit: format!("photo search ({} hits)", photos.len()),
        pictures: found,
    })
}

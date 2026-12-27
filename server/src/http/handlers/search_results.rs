use acloud_core::Cloud;
use acloud_files::{Of, Search as Matching, Within};
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, drive, places, views};

const LIMIT: u16 = 100;

#[laravel::query]
pub struct Search {
    #[default]
    q: String,
    place: Option<String>,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(search): Query<Search>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let query = search.q.trim().to_owned();
    let place = place_filter(search.place.as_deref())?;
    Ok(inertia::render(
        "files/Collection",
        lazy_page(
            &["collection", "query", "entries"],
            found_data(Cloud::clone(&cloud), account.user.id, query, place),
        ),
    ))
}

async fn found_data(
    cloud: Cloud,
    user_id: i64,
    query: String,
    place: Within<'static>,
) -> Result<Value> {
    let found = if query.is_empty() {
        Vec::new()
    } else {
        let search = Matching {
            text: &query,
            within: place,
            is_dir: None,
            types: &[],
        };
        drive::first(&cloud, user_id, Of::Matching(&search), LIMIT).await?
    };
    let mut entries = views::file_entries(&found);
    places::fill(&cloud, user_id, &mut entries).await;

    Ok(json!({ "collection": "search", "query": query, "entries": entries }))
}

fn place_filter(wanted: Option<&str>) -> Result<Within<'static>> {
    Ok(match wanted.filter(|wanted| !wanted.is_empty()) {
        None => Within::Everything,
        Some("root") => Within::Own,
        Some("shared") => Within::Shared,
        Some(id) => Within::Folder(
            id.parse()
                .map_err(|_| acloud_base::Error::invalid("place", "root, shared or a folder id"))?,
        ),
    })
}

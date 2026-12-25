use acloud_core::Cloud;
use acloud_core::files::PlaceFilter;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, places, views};

const LIMIT: i64 = 100;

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
    place: PlaceFilter,
) -> Result<Value> {
    let found = if query.is_empty() {
        Vec::new()
    } else {
        cloud
            .files
            .search_in(user_id, &query, LIMIT, place)
            .await?
    };
    let mut entries = views::file_entries(&found);
    places::fill(&cloud, user_id, &mut entries).await;

    Ok(json!({ "collection": "search", "query": query, "entries": entries }))
}

fn place_filter(wanted: Option<&str>) -> Result<PlaceFilter> {
    Ok(match wanted.filter(|wanted| !wanted.is_empty()) {
        None => PlaceFilter::Any,
        Some("root") => PlaceFilter::Root,
        Some("shared") => PlaceFilter::Shared,
        Some(id) => PlaceFilter::Folder(
            id.parse()
                .map_err(|_| acloud_core::Error::invalid("place", "root, shared or a folder id"))?,
        ),
    })
}

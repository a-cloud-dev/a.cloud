use acloud_api::SearchAnswer;
use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_search::Mode;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::global_search::{Term, request};
use crate::config::ClusterConfig;
use crate::http::Result;
use crate::http::middleware::zone;
use crate::support::{Account, search_views};

const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 50;
const INSTANT_LIMIT: u32 = 3;

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(term): Query<Term>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    http_request: Request,
) -> Result<Json<SearchAnswer>> {
    let limit =
        usize::try_from(term.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)).unwrap_or(20);
    let (snapshot, trust) = zone::resolve_request_trust(&http_request, &cloud, &cluster).await?;
    let found = cloud
        .find_in_trust(
            &Ctx::person(account.user.id, &cloud.iam),
            &request(&term, Mode::Full, limit),
            (&snapshot, &trust),
        )
        .await?;

    Ok(Json(search_views::answer(&found, |offset| {
        offset.to_string()
    })))
}

pub async fn results(
    Authenticated(account): Authenticated<Account>,
    Query(term): Query<Term>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    http_request: Request,
) -> Result<Page> {
    let asked = request(
        &term,
        Mode::Full,
        usize::try_from(DEFAULT_LIMIT).unwrap_or(20),
    );
    let query = asked.text.clone();
    let (snapshot, trust) = zone::resolve_request_trust(&http_request, &cloud, &cluster).await?;
    let found = cloud
        .find_in_trust(
            &Ctx::person(account.user.id, &cloud.iam),
            &asked,
            (&snapshot, &trust),
        )
        .await?;
    let answer: SearchAnswer = search_views::answer(&found, |offset| offset.to_string());

    Ok(inertia::render("search/Results", props! { query, answer }))
}

pub async fn instant(
    Authenticated(account): Authenticated<Account>,
    Query(term): Query<Term>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    http_request: Request,
) -> Result<Json<SearchAnswer>> {
    let limit =
        usize::try_from(term.limit.unwrap_or(INSTANT_LIMIT).clamp(1, INSTANT_LIMIT)).unwrap_or(3);
    let (snapshot, trust) = zone::resolve_request_trust(&http_request, &cloud, &cluster).await?;
    let found = cloud
        .find_in_trust(
            &Ctx::person(account.user.id, &cloud.iam),
            &request(&term, Mode::Instant, limit),
            (&snapshot, &trust),
        )
        .await?;

    Ok(Json(search_views::answer(&found, |offset| {
        offset.to_string()
    })))
}

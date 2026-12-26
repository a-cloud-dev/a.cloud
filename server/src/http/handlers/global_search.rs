use std::time::Duration;

use acloud_api::{Person, SearchAnswer};
use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_core::access::{TargetKind, decide};
use acloud_core::search::{Kind, Mode, Patience, Request};
use acloud_files::{Of, Search, Within};
use laravel::config::Section;
use laravel::prelude::*;

use crate::config::ClusterConfig;
use crate::http::Result;
use crate::http::middleware::zone;
use crate::support::{Account, drive, places, search_views, views};

const PART_TIMEOUT: Duration = Duration::from_millis(400);
const DEFAULT_LIMIT: u32 = 5;
const MAX_LIMIT: u32 = 10;

#[laravel::query]
pub struct Term {
    #[default]
    q: String,
    pub(super) limit: Option<u32>,
    mode: Option<String>,
    kinds: Option<String>,
    cursor: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    #[serde(rename = "in")]
    within: Option<String>,
    #[default]
    longer: bool,
}

impl Term {
    const fn patience(&self) -> Patience {
        if self.longer {
            Patience::Longer
        } else {
            Patience::Usual
        }
    }
}

pub fn request(me: i64, term: &Term, mode: Mode, limit: usize) -> Request {
    Request {
        user: me,
        query: term.q.trim().to_owned(),
        mode,
        patience: term.patience(),
        kinds: term
            .kinds
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .filter_map(Kind::parse)
            .collect(),
        limit,
        offset: term
            .cursor
            .as_deref()
            .and_then(|cursor| cursor.parse().ok())
            .unwrap_or(0),
        after: term.from,
        before: term.to,
        within: term.within.clone(),
        now: unix_now(),
    }
}

async fn within<T>(
    (name, budget): (&str, Duration),
    part: impl Future<Output = Result<T>>,
) -> std::result::Result<T, String> {
    match tokio::time::timeout(budget, part).await {
        Ok(Ok(found)) => Ok(found),
        Ok(Err(_)) | Err(_) => {
            tracing::warn!(part = name, "a part of the search failed or took too long");
            Err(name.to_owned())
        }
    }
}

async fn people(cloud: &Cloud, me: i64, query: &str, limit: usize) -> Result<Vec<Person>> {
    let found = cloud
        .users
        .list(
            &query.to_lowercase(),
            i64::try_from(limit + 1).unwrap_or(6),
            0,
        )
        .await?;
    Ok(found
        .iter()
        .filter(|user| user.id != me && !user.is_disabled)
        .take(limit)
        .map(views::person)
        .collect())
}

async fn files(
    cloud: &Cloud,
    me: i64,
    query: &str,
    limit: usize,
) -> Result<Vec<acloud_api::FileEntry>> {
    let search = Search {
        text: query,
        within: Within::Everything,
        is_dir: None,
        types: &[],
    };
    let most = u16::try_from(limit).unwrap_or(5);
    let found = drive::first(cloud, me, Of::Matching(&search), most).await?;
    let mut entries = views::file_entries(&found);
    places::fill(cloud, me, &mut entries).await;
    Ok(entries)
}

fn or_empty<T>(result: std::result::Result<Vec<T>, String>, late: &mut Vec<String>) -> Vec<T> {
    result.unwrap_or_else(|name| {
        late.push(name);
        Vec::new()
    })
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(term): Query<Term>,
    cloud: Inject<Cloud>,
    cluster: Section<ClusterConfig>,
    request: laravel::http::Request,
) -> Result<Response> {
    let page = !request.expects_json()
        && request
            .acceptable_types()
            .first()
            .is_some_and(|preferred| preferred == "text/html");
    if page {
        let target = format!(
            "/search/results?{}",
            request.uri().query().unwrap_or_default()
        );
        return Ok(Redirect::to(&target).into_response());
    }
    Ok(answer(account, term, cloud, &cluster, &request)
        .await?
        .into_response())
}

async fn gated_part<T>(
    allowed: bool,
    part: (&str, Duration),
    found: impl Future<Output = Result<Vec<T>>>,
) -> std::result::Result<Vec<T>, String> {
    if allowed {
        within(part, found).await
    } else {
        Ok(Vec::new())
    }
}

async fn answer(
    account: Account,
    term: Term,
    cloud: Inject<Cloud>,
    cluster: &ClusterConfig,
    http_request: &laravel::http::Request,
) -> Result<Json<SearchAnswer>> {
    let query = term.q.trim().to_owned();
    let limit =
        usize::try_from(term.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)).unwrap_or(5);
    let me = account.user.id;
    let mode = match term.mode.as_deref() {
        Some("full") => Mode::Full,
        _ => Mode::Instant,
    };
    let (snapshot, trust) = zone::resolve_request_trust(http_request, &cloud, cluster).await?;
    let req = request(me, &term, mode, limit);
    if query.is_empty() || term.mode.is_some() {
        let found = cloud
            .search
            .search_in_trust(&req, &snapshot, &trust)
            .await?;
        return Ok(Json(search_views::answer(&found, |offset| {
            offset.to_string()
        })));
    }
    let budget = term.patience().or_longer(PART_TIMEOUT);
    let can = |app| decide(&snapshot, &trust, TargetKind::App, app).is_allowed();
    let (found, files, people) = tokio::join!(
        cloud.search.search_in_trust(&req, &snapshot, &trust),
        gated_part(
            can("files"),
            ("files", budget),
            files(&cloud, me, &query, limit)
        ),
        gated_part(
            can("people"),
            ("people", budget),
            people(&cloud, me, &query, limit)
        ),
    );
    let mut answer = search_views::answer(&found?, |offset| offset.to_string());
    let mut late = std::mem::take(&mut answer.late);
    answer.files = or_empty(files, &mut late);
    answer.people = or_empty(people, &mut late);
    answer.late = late;

    Ok(Json(answer))
}

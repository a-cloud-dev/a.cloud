use acloud_api::{SearchBackfill, SearchBacklog, SearchEmbeddingSettings, SearchSettings};
use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_platform::SearchIndex;
use acloud_search::{
    EmbeddingChange, EmbeddingSettings, Kind, Progress, backlog, configure, embeddings, progress,
    start_backfill, try_again,
};
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::{Account, search_views};
use crate::support::{by, props::lazy_page};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Embeddings {
    enabled: bool,
    remote: bool,
    #[serde(default)]
    endpoint: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    rerank: bool,
    #[serde(default)]
    confirm_remote: bool,
    #[serde(default)]
    kinds: Option<Vec<String>>,
}

fn settings_view(found: &EmbeddingSettings) -> SearchEmbeddingSettings {
    SearchEmbeddingSettings {
        enabled: found.enabled,
        remote: found.remote,
        endpoint: found.endpoint.clone(),
        model: found.model.clone(),
        rerank: found.rerank,
        confirmed_by: found.confirmed_by,
        kinds: found
            .kinds
            .iter()
            .map(|kind| search_views::kind(*kind))
            .collect(),
    }
}

fn backfill_view(found: &Progress) -> SearchBackfill {
    SearchBackfill {
        running: found.running,
        queued: found.queued,
        total: found.total,
        source: found.source.clone(),
        started_at: found.started_at,
        finished_at: found.finished_at,
    }
}

async fn view(cloud: &Cloud) -> Result<SearchSettings> {
    let has_vectors = cloud.search.has_vectors().await?;
    let mut connection = cloud.base.connection().await?;
    let backlog = backlog(&mut connection).await?;
    Ok(SearchSettings {
        embeddings: settings_view(&embeddings(&mut connection).await?),
        backfill: backfill_view(&progress(&mut connection).await?),
        backlog: SearchBacklog {
            pending: backlog.pending,
            claimed: backlog.claimed,
            dead: backlog.dead,
        },
        vectors_available: has_vectors,
        embedder_available: cloud.search.has_embedder(),
    })
}

pub async fn show(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Search",
        lazy_page(&["settings"], search_data(Cloud::clone(&cloud))),
    ))
}

async fn search_data(cloud: Cloud) -> Result<Value> {
    let settings = view(&cloud).await?;

    Ok(json!({ "settings": settings }))
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<Embeddings>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let client = by::client(&arrived);
    let kinds = input.kinds.map(|names| {
        names
            .iter()
            .filter_map(|name| Kind::parse(name))
            .collect::<Vec<_>>()
    });
    let change = EmbeddingChange {
        enabled: input.enabled,
        remote: input.remote,
        endpoint: input.endpoint.unwrap_or_default(),
        model: input.model.unwrap_or_default(),
        rerank: input.rerank,
        confirm_remote: input.confirm_remote,
        kinds,
    };
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let mut tx = cloud.base.begin();
    configure(&mut tx, &ctx, (&client.address, &client.agent), &change).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}

pub async fn backfill(cloud: Inject<Cloud>) -> Result<Redirect> {
    let mut tx = cloud.base.begin();
    start_backfill(&mut tx, cloud.search.sources()).await?;
    tx.commit().await?;
    SearchIndex::new(cloud.known_rights.clone())
        .ask_again(DEFAULT_COMPONENT_SCOPE, DEFAULT_COMPONENT_SCOPE)
        .await
        .map_err(|error| laravel::Error::new(500, error))?;

    Ok(Redirect::back())
}

pub async fn retry(cloud: Inject<Cloud>) -> Result<Redirect> {
    try_again(&mut *cloud.base.connection().await?).await?;

    Ok(Redirect::back())
}

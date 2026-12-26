use acloud_api::{SearchBackfill, SearchBacklog, SearchEmbeddingSettings, SearchSettings};
use acloud_core::Cloud;
use acloud_core::capabilities::Capabilities;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_core::search::{EmbeddingChange, EmbeddingSettings, Kind};
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::props::lazy_page;
use crate::support::{Account, search_views};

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

fn backfill_view(found: &acloud_core::search::backfill::Progress) -> SearchBackfill {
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
    let backlog = cloud.search.backlog().await?;
    Ok(SearchSettings {
        embeddings: settings_view(&cloud.search.embedding_settings().await?),
        backfill: backfill_view(&cloud.search.backfill_progress().await?),
        backlog: SearchBacklog {
            pending: backlog.pending,
            claimed: backlog.claimed,
            dead: backlog.dead,
        },
        vectors_available: cloud.search.vectors_ready().await?,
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
    Valid(input): Valid<Embeddings>,
) -> Result<Json<SearchSettings>> {
    let kinds = input.kinds.map(|names| {
        names
            .iter()
            .filter_map(|name| Kind::parse(name))
            .collect::<Vec<_>>()
    });
    cloud
        .search
        .configure_embeddings(
            account.user.id,
            &EmbeddingChange {
                enabled: input.enabled,
                remote: input.remote,
                endpoint: input.endpoint.unwrap_or_default(),
                model: input.model.unwrap_or_default(),
                rerank: input.rerank,
                confirm_remote: input.confirm_remote,
                kinds,
            },
        )
        .await?;

    Ok(Json(view(&cloud).await?))
}

pub async fn backfill(cloud: Inject<Cloud>) -> Result<Json<SearchSettings>> {
    cloud.search.backfill_start().await?;
    Capabilities::new(cloud.db.clone())
        .request_reindex(DEFAULT_COMPONENT_SCOPE, DEFAULT_COMPONENT_SCOPE)
        .await
        .map_err(|error| laravel::Error::new(500, error))?;

    Ok(Json(view(&cloud).await?))
}

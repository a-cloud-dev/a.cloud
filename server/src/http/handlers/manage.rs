use acloud_api::{ManageKeyView, ManagerAbility, OfferedSettings, WantedState};
use acloud_core::Cloud;
use acloud_core::iam::Operator;
use acloud_people::managers::{Ability, Opened, open_key};
use acloud_plugins::RegistryClient;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use serde_json::Value;

use crate::http::{Failure, Result};
use crate::services::app_file::{self, Desk, Problem, Taken};
use crate::services::component_runtime::Engine;
use crate::support::by::client;
use crate::support::managers::ability_view;

const WRONG_PER_MINUTE: u32 = 10;

pub(crate) async fn opened(cloud: &Cloud, arrived: &Request) -> Result<Opened> {
    let address = client(arrived).address;
    let bucket = format!("manage-wrong:{}", acloud_base::address_key(&address));
    let limit = Limit::per_minute(WRONG_PER_MINUTE);
    let secret = arrived.bearer_token().unwrap_or_default();
    let mut tx = cloud.base.begin();
    match open_key(&mut tx, secret, &address).await {
        Ok(opened) => {
            tx.commit().await?;
            Ok(opened)
        }
        Err(acloud_base::Error::Unauthorized) => {
            if rate_limit::check(&bucket, limit).await?.is_err() {
                return Err(Failure::from(laravel::abort(429)));
            }
            rate_limit::hit(&bucket, limit).await?;
            tracing::warn!(%address, "a wrong key for the management of apps");
            Err(Failure::from(laravel::abort_with(
                401,
                "this key opens nothing",
            )))
        }
        Err(other) => Err(other.into()),
    }
}

fn abilities(opened: &Opened) -> Vec<ManagerAbility> {
    let known = opened
        .abilities
        .iter()
        .filter_map(|one| one.parse::<Ability>().ok());
    known.map(ability_view).collect()
}

pub(crate) async fn key(cloud: Inject<Cloud>, arrived: Request) -> Result<Json<ManageKeyView>> {
    let opened = opened(&cloud, &arrived).await?;
    Ok(Json(ManageKeyView {
        abilities: abilities(&opened),
        manager: opened.manager_id,
        key: opened.name,
        apps: opened.apps.unwrap_or_default(),
        expires_at: opened.expires_at,
    }))
}

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanInput {
    wanted: Value,
}

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyInput {
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    seen: String,
    wanted: Value,
}

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdoptInput {
    #[validate(required.message("required"), max_length(48).message("max_length::max"))]
    set: String,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    pools: Vec<String>,
    #[serde(default)]
    apps: Vec<String>,
}

#[laravel::query]
pub(crate) struct StateQuery {
    set: Option<String>,
}

#[laravel::query]
pub(crate) struct VersionQuery {
    version: Option<String>,
}

fn read(wanted: Value) -> std::result::Result<WantedState, Problem> {
    app_file::read(wanted).map_err(|sentence| Problem::wrong(vec![sentence]))
}

fn answered<T: serde::Serialize>(answer: std::result::Result<T, Problem>) -> Result<Response> {
    match answer {
        Ok(answer) => Ok(Json(answer).into_response()),
        Err(problem) => problem.into_response(),
    }
}

async fn operator(cloud: &Cloud, arrived: &Request, set: &str) -> Result<Operator> {
    let key = opened(cloud, arrived).await?.on(set)?;
    Ok(Operator::with_key(key, client(arrived)))
}

pub(crate) async fn plan(
    cloud: Inject<Cloud>,
    registry: Inject<RegistryClient>,
    runtime: Inject<Engine>,
    input: ValidRequest<PlanInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let wanted = match read(input.wanted) {
        Ok(wanted) => wanted,
        Err(problem) => {
            opened(&cloud, &arrived).await?;
            return problem.into_response();
        }
    };
    let desk = Desk {
        cloud: &cloud,
        client: &registry,
        runtime: &runtime,
        operator: operator(&cloud, &arrived, &wanted.set).await?,
    };
    answered(desk.plan(&wanted).await)
}

pub(crate) async fn apply(
    cloud: Inject<Cloud>,
    registry: Inject<RegistryClient>,
    runtime: Inject<Engine>,
    input: ValidRequest<ApplyInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let wanted = match read(input.wanted) {
        Ok(wanted) => wanted,
        Err(problem) => {
            opened(&cloud, &arrived).await?;
            return problem.into_response();
        }
    };
    let desk = Desk {
        cloud: &cloud,
        client: &registry,
        runtime: &runtime,
        operator: operator(&cloud, &arrived, &wanted.set).await?,
    };
    answered(desk.apply(&wanted, &input.seen).await)
}

pub(crate) async fn adopt(
    cloud: Inject<Cloud>,
    registry: Inject<RegistryClient>,
    runtime: Inject<Engine>,
    input: ValidRequest<AdoptInput>,
) -> Result<Response> {
    let (input, arrived) = input.into_parts();
    let desk = Desk {
        cloud: &cloud,
        client: &registry,
        runtime: &runtime,
        operator: operator(&cloud, &arrived, &input.set).await?,
    };
    let taken = Taken {
        sources: &input.sources,
        pools: &input.pools,
        apps: &input.apps,
    };
    match desk.adopt(&taken).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(problem) => problem.into_response(),
    }
}

pub(crate) async fn state(
    cloud: Inject<Cloud>,
    registry: Inject<RegistryClient>,
    runtime: Inject<Engine>,
    query: Query<StateQuery>,
    arrived: Request,
) -> Result<Response> {
    let set = query.0.set.unwrap_or_else(|| "main".to_owned());
    let desk = Desk {
        cloud: &cloud,
        client: &registry,
        runtime: &runtime,
        operator: operator(&cloud, &arrived, &set).await?,
    };
    answered(desk.state(&set).await)
}

pub(crate) async fn settings(
    Params(app): Params<String>,
    cloud: Inject<Cloud>,
    registry: Inject<RegistryClient>,
    runtime: Inject<Engine>,
    query: Query<VersionQuery>,
    arrived: Request,
) -> Result<Response> {
    let desk = Desk {
        cloud: &cloud,
        client: &registry,
        runtime: &runtime,
        operator: operator(&cloud, &arrived, "main").await?,
    };
    let found = desk.settings(&app, query.0.version.as_deref()).await;
    let found = found.map(|(version, settings)| OfferedSettings {
        app,
        version,
        settings,
    });
    answered(found)
}

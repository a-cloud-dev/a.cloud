use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::http::handlers::admin_component_engine;
use crate::http::handlers::admin_store_registry::store_view;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;
use crate::support::props::lazy_page;

pub(crate) async fn index(
    Authenticated(_account): Authenticated<Account>,
    Query(query): Query<admin_component_engine::StoreQuery>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
) -> Result<Page> {
    Ok(inertia::render(
        "admin/Store",
        lazy_page(
            &["store", "engine"],
            store_data(
                Cloud::clone(&cloud),
                ComponentRuntime::clone(&runtime),
                query.select,
            ),
        ),
    ))
}

async fn store_data(
    cloud: Cloud,
    runtime: ComponentRuntime,
    select: Option<String>,
) -> Result<Value> {
    let store = store_view(&cloud).await?;
    let engine = admin_component_engine::build(&cloud, &runtime, select.as_deref()).await?;
    Ok(json!({ "store": store, "engine": engine }))
}

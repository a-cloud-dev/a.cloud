use acloud_core::Cloud;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::http::handlers::admin_component_engine;
use crate::http::handlers::admin_store_registry::store_view;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;

pub(crate) async fn index(
    Authenticated(_account): Authenticated<Account>,
    Query(query): Query<admin_component_engine::StoreQuery>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
) -> Result<Page> {
    let (for_store, for_engine) = (Cloud::clone(&cloud), Cloud::clone(&cloud));
    let runtime = ComponentRuntime::clone(&runtime);
    Ok(inertia::render(
        "admin/Store",
        props! {
            store => inertia::lazy(async move || -> laravel::Result<_> {
                Ok(store_view(&for_store).await?)
            }),
            engine => inertia::lazy(async move || -> laravel::Result<_> {
                Ok(admin_component_engine::build(&for_engine, &runtime, query.select.as_deref()).await?)
            }),
        },
    ))
}

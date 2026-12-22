use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{plugin_editor, plugin_runtime};

#[cfg(feature = "component-runtime")]
const MAX_PLUGIN_BODY: usize = 256 * 1024;

pub fn public(route: &mut Router) {
    route.get(
        "/plugin-assets/{plugin}/{version}/{*file}",
        plugin_runtime::asset,
    );
    route
        .post("/plugins/{plugin}/webhooks/{hook}", plugin_runtime::webhook)
        .middleware(Throttle::per_minute(120).bucket("plugin-webhook"));
    route
        .get("/p/{plugin}/{*path}", plugin_runtime::public_get)
        .middleware(Throttle::per_minute(60).bucket("plugin-public"));
    route
        .post("/p/{plugin}/{*path}", plugin_runtime::public_post)
        .middleware(Throttle::per_minute(30).bucket("plugin-public-post"));
}

#[cfg(feature = "component-runtime")]
fn api(route: &mut Router) {
    use crate::http::handlers::plugin_api;

    let throttle = || Throttle::per_minute(600).bucket("plugin-api");
    route
        .any("/plugins/{plugin}/api", plugin_api::root)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .any("/plugins/{plugin}/api/{*path}", plugin_api::path)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
}

pub fn authenticated(route: &mut Router) {
    #[cfg(feature = "component-runtime")]
    api(route);
    route.get("/apps/{plugin}", plugin_runtime::app_root);
    route.get("/apps/{plugin}/{*path}", plugin_runtime::app_path);
    route.post("/plugins/{plugin}/action", plugin_runtime::action);
    route.get("/plugins/slots", plugin_runtime::slots);
    route.get("/plugins/links", plugin_runtime::links);
    route.get("/files/mounts", plugin_runtime::mounts);
    route.get("/files/{id}/edit/{plugin}", plugin_editor::show);
    route
        .put("/files/{id}/plugin-bytes", plugin_editor::save)
        .middleware(LimitBody::megabytes(32));
}

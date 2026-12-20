use laravel::http::middleware::{LimitBody, Throttle, Timeout};
use laravel::prelude::*;

use crate::http::handlers::{design_creations, design_live, plugin_editor, plugin_runtime};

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

pub fn authenticated(route: &mut Router) {
    route.get("/apps/{plugin}", plugin_runtime::app_root);
    route.get("/apps/{plugin}/{*path}", plugin_runtime::app_path);
    route.post("/plugins/{plugin}/action", plugin_runtime::action);
    route.get("/plugins/slots", plugin_runtime::slots);
    route.get("/plugins/links", plugin_runtime::links);
    route.get("/files/mounts", plugin_runtime::mounts);
    route.post("/files/designs", design_creations::store);
    route
        .get("/files/{id}/design-live", design_live::show)
        .middleware((design_live::ensure_design_live_enabled, Timeout::none()));
    route.get("/files/{id}/edit/{plugin}", plugin_editor::show);
    route
        .put("/files/{id}/plugin-bytes", plugin_editor::save)
        .middleware(LimitBody::megabytes(32));
}

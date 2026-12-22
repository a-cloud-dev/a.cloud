use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{plugin_api, plugin_pages, plugin_realm};

const MAX_PLUGIN_BODY: usize = 256 * 1024;

pub fn public(route: &mut Router) {
    route.get("/plugin-realm", plugin_realm::show);
}

fn pages(route: &mut Router) {
    let throttle = || Throttle::per_minute(600).bucket("plugin-page");
    route.get("/apps/{plugin}/bundle/{file}", plugin_realm::bundle);
    route.get("/apps/{plugin}/logo/{sha256}", plugin_pages::logo);
    route
        .any("/apps/{plugin}", plugin_pages::root)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .any("/apps/{plugin}/{*path}", plugin_pages::path)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
}

pub fn authenticated(route: &mut Router) {
    pages(route);

    let throttle = || Throttle::per_minute(600).bucket("plugin-api");
    route
        .any("/plugins/{plugin}/api", plugin_api::root)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .any("/plugins/{plugin}/api/{*path}", plugin_api::path)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
}

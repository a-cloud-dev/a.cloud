use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;

const MAX_PLUGIN_BODY: usize = 256 * 1024;

pub fn authenticated(route: &mut Router) {
    use crate::http::handlers::plugin_api;

    let throttle = || Throttle::per_minute(600).bucket("plugin-api");
    route
        .any("/plugins/{plugin}/api", plugin_api::root)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .any("/plugins/{plugin}/api/{*path}", plugin_api::path)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
}

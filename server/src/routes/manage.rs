use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::handlers::manage;
use crate::http::middleware::{PerNetwork, ensure_zone_access};

const MAX_FILE: usize = 1024 * 1024;

pub fn routes(route: &mut Router) {
    let door = (
        PerNetwork("manage"),
        ensure_zone_access,
        LimitBody::bytes(MAX_FILE),
        Timeout::after(10.minutes()),
    );
    route
        .prefix("/manage/v1")
        .middleware(door)
        .group(door_of_keys);
}

fn door_of_keys(route: &mut Router) {
    route.get("/key", manage::key);
    route.get("/state", manage::state);
    route.get("/apps/{id}/settings", manage::settings);
    route.post("/plan", manage::plan);
    route.post("/apply", manage::apply);
    route.post("/adopt", manage::adopt);
}

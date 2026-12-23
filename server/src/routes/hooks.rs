use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;

use crate::http::handlers::hooks;

const PER_SENDER_AND_MINUTE: u32 = 120;

pub fn routes(route: &mut Router) {
    route
        .post("/hooks/{plugin}/{key}", hooks::receive)
        .middleware((
            LimitBody::bytes(hooks::MAX_BODY),
            Throttle::per_minute(PER_SENDER_AND_MINUTE).bucket("hooks"),
        ));
}

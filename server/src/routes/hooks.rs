use laravel::http::middleware::{LimitBody, Throttle, Timeout};
use laravel::prelude::*;

use crate::http::handlers::hooks;

const PER_SENDER_AND_MINUTE: u32 = 120;
const ANSWERED_WITHIN_SECONDS: i64 = 10;

pub fn routes(route: &mut Router) {
    route
        .post("/hooks/{plugin}/{key}", hooks::receive)
        .middleware((
            LimitBody::bytes(hooks::MAX_BODY),
            Timeout::after(ANSWERED_WITHIN_SECONDS.seconds()),
            Throttle::per_minute(PER_SENDER_AND_MINUTE).bucket("hooks"),
        ));
}

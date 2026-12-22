use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    meet_events, meet_guests, meet_pages, meet_requests, meet_rooms, meet_tokens,
};
use crate::http::middleware::{ensure_calls, needs_media};
use crate::identity::guard::bound_session;

pub fn routes(route: &mut Router) {
    route
        .middleware((ensure_calls, Authenticate, bound_session))
        .group(members);
    route.middleware((ensure_calls, bound_session)).group(open);
}

fn members(route: &mut Router) {
    route.get("/meet", meet_pages::index);
    route
        .post("/meet", meet_rooms::store)
        .middleware(Throttle::per_minute(20).bucket("meet-create"));
    route
        .post("/meet/rooms", meet_rooms::api)
        .middleware(Throttle::per_minute(20).bucket("meet-create"));
    route.post("/meet/join", meet_rooms::join);
    route.put("/meet/{code}/requests/{id}", meet_requests::update);
    route.put("/meet/{code}/chat", meet_requests::chat);
}

fn open(route: &mut Router) {
    route
        .get("/meet/{code}", meet_pages::show)
        .middleware(needs_media);
    route
        .post("/meet/{code}/guest", meet_guests::store)
        .middleware(Throttle::per_minute(10).bucket("meet-guest"));
    route
        .get("/meet/{code}/events", meet_events::show)
        .middleware(Throttle::per_minute(30).bucket("meet-events"));
    route
        .post("/meet/{code}/token", meet_tokens::store)
        .middleware(Throttle::per_minute(30).bucket("meet-token"));
}

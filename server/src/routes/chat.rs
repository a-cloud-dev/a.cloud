use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitBody, Throttle, Timeout};
use laravel::prelude::*;

use crate::http::handlers::{
    chat_calls, chat_events, chat_files, chat_hits, chat_media, chat_messages, chat_pages,
    chat_rooms, chat_settings, chat_thumbnails,
};
use crate::http::middleware::needs_media;
use crate::identity::guard::bound_session;

const UPLOAD_MEGABYTES: usize = 100;

pub fn routes(route: &mut Router) {
    route
        .middleware((Authenticate, bound_session))
        .group(members);
}

fn members(route: &mut Router) {
    route
        .get("/chat", chat_pages::index)
        .middleware(needs_media);
    route
        .get("/chat/events", chat_events::show)
        .middleware(Timeout::none());
    route
        .get("/chat/media/{id}/thumbnail", chat_thumbnails::show)
        .middleware(Timeout::none());
    route
        .get("/chat/media/{id}", chat_media::show)
        .middleware(Timeout::none());
    route
        .post("/chat/uploads", chat_media::store)
        .middleware((LimitBody::megabytes(UPLOAD_MEGABYTES), Timeout::none()));
    route.get("/chat/hit/{position}", chat_hits::show);
    route
        .get("/chat/{room}", chat_pages::show)
        .middleware(needs_media);
    route
        .post("/chat/rooms", chat_rooms::store)
        .middleware(Throttle::per_minute(20).bucket("chat-create"));
    messages(route);
    route.post("/chat/rooms/{room}/read", chat_messages::read);
    route.put("/chat/rooms/{room}/typing", chat_messages::typing);
    route.post("/chat/rooms/{room}/members", chat_rooms::invite);
    settings(route);
    route.post("/chat/rooms/{room}/files", chat_files::share);
    route.post("/chat/media/{id}/save", chat_files::save);
    route.post("/chat/rooms/{room}/join", chat_rooms::join);
    route.post("/chat/rooms/{room}/leave", chat_rooms::leave);
    route
        .post("/chat/rooms/{room}/call", chat_calls::store)
        .middleware(Throttle::per_minute(30).bucket("chat-call"));
    route.delete("/chat/rooms/{room}/call", chat_calls::destroy);
}

fn messages(route: &mut Router) {
    route.post("/chat/rooms/{room}/messages", chat_messages::store);
    route.put("/chat/rooms/{room}/messages/{event}", chat_messages::update);
    route.delete(
        "/chat/rooms/{room}/messages/{event}",
        chat_messages::destroy,
    );
    route.post(
        "/chat/rooms/{room}/messages/{event}/reactions",
        chat_messages::react,
    );
}

fn settings(route: &mut Router) {
    route.put("/chat/rooms/{room}", chat_settings::update);
    route.put("/chat/rooms/{room}/members/{username}", chat_settings::role);
    route.delete("/chat/rooms/{room}/members/{username}", chat_settings::kick);
    route.post("/chat/rooms/{room}/bans/{username}", chat_settings::ban);
    route.delete("/chat/rooms/{room}/bans/{username}", chat_settings::unban);
    route.put(
        "/chat/rooms/{room}/notifications",
        chat_settings::notifications,
    );
}

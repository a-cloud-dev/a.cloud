use acloud_core::Cloud;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post, put};

use crate::config::MatrixConfig;
use crate::state::Matrix;
use crate::{
    backup, create, cross_signing, devices, directory, discovery, ephemeral, keys, login, media,
    membership, misc, profile, push_rules, pushers, relations, room_api, send, sync, to_device,
};

const BODY_LIMIT: usize = 2 * 1024 * 1024;

fn media_body_limit() -> usize {
    usize::try_from(media::UPLOAD_LIMIT).unwrap_or(BODY_LIMIT)
}

fn routes_1() -> Router<Matrix> {
    Router::new()
        .route("/capabilities", get(discovery::capabilities))
        .route("/login", get(login::flows).post(login::login))
        .route("/logout", post(login::logout))
        .route("/logout/all", post(login::logout_all))
        .route("/account/whoami", get(login::whoami))
        .route("/profile/{user_id}", get(profile::show))
        .route(
            "/user/{user_id}/openid/request_token",
            post(profile::openid_token),
        )
        .route(
            "/profile/{user_id}/displayname",
            get(profile::displayname).put(profile::set_displayname),
        )
        .route("/profile/{user_id}/avatar_url", get(profile::avatar_url))
        .route(
            "/presence/{user_id}/status",
            get(profile::presence).put(profile::set_presence),
        )
        .route("/createRoom", post(create::create))
        .route("/user_directory/search", post(directory::search))
        .route("/joined_rooms", get(room_api::joined_rooms))
        .route("/join/{room}", post(membership::join))
        .route("/rooms/{room}/join", post(membership::join_room))
        .route("/rooms/{room}/leave", post(membership::leave))
        .route("/rooms/{room}/forget", post(membership::forget))
}

fn routes_2() -> Router<Matrix> {
    Router::new()
        .route("/rooms/{room}/invite", post(membership::invite))
        .route("/rooms/{room}/kick", post(membership::kick))
        .route("/rooms/{room}/ban", post(membership::ban))
        .route("/rooms/{room}/unban", post(membership::unban))
        .route("/rooms/{room}/state", get(room_api::state))
        .route(
            "/rooms/{room}/state/{kind}",
            get(room_api::state_event_keyless).put(room_api::set_state_keyless),
        )
        .route(
            "/rooms/{room}/state/{kind}/{key}",
            get(room_api::state_event).put(room_api::set_state),
        )
        .route("/rooms/{room}/members", get(room_api::members))
        .route(
            "/rooms/{room}/joined_members",
            get(room_api::joined_members),
        )
        .route("/rooms/{room}/send/{kind}/{txn}", put(send::send))
        .route("/rooms/{room}/redact/{event}/{txn}", put(send::redact))
        .route("/rooms/{room}/messages", get(send::messages))
        .route("/rooms/{room}/threads", get(relations::threads))
        .route("/rooms/{room}/relations/{event}", get(relations::all))
        .route(
            "/rooms/{room}/relations/{event}/{rel_type}",
            get(relations::by_type),
        )
        .route(
            "/rooms/{room}/relations/{event}/{rel_type}/{kind}",
            get(relations::by_type_and_kind),
        )
        .route("/rooms/{room}/event/{event}", get(send::event))
        .route("/rooms/{room}/context/{event}", get(send::context))
        .route("/sync", get(sync::sync))
        .route("/pushrules/", get(push_rules::all))
        .route("/pushrules/{scope}/", get(push_rules::global))
        .route(
            "/pushrules/{scope}/{kind}/{id}",
            get(push_rules::show)
                .put(push_rules::put)
                .delete(push_rules::remove),
        )
        .route(
            "/pushrules/{scope}/{kind}/{id}/enabled",
            get(push_rules::get_enabled).put(push_rules::set_enabled),
        )
        .route(
            "/pushrules/{scope}/{kind}/{id}/actions",
            get(push_rules::get_actions).put(push_rules::set_actions),
        )
}

fn routes_3() -> Router<Matrix> {
    Router::new()
        .route("/pushers", get(pushers::list))
        .route("/pushers/set", post(pushers::set))
        .route("/notifications", get(pushers::notifications))
        .route("/thirdparty/protocols", get(misc::third_party_protocols))
        .route("/account/3pid", get(misc::threepids))
        .route(
            "/publicRooms",
            get(misc::public_rooms).post(misc::public_rooms),
        )
        .route("/voip/turnServer", get(misc::turn_server))
        .route("/user/{user}/rooms/{room}/tags", get(misc::tags))
        .route(
            "/user/{user}/rooms/{room}/tags/{tag}",
            put(misc::set_tag).delete(misc::remove_tag),
        )
        .route("/keys/upload", post(keys::upload))
        .route("/keys/query", post(keys::query))
        .route("/keys/claim", post(keys::claim))
        .route("/keys/changes", get(keys::changes))
        .route("/keys/device_signing/upload", post(cross_signing::upload))
        .route("/keys/signatures/upload", post(cross_signing::signatures))
        .route("/sendToDevice/{kind}/{txn}", put(to_device::send))
        .route(
            "/room_keys/version",
            post(backup::create).get(backup::latest),
        )
        .route(
            "/room_keys/version/{version}",
            get(backup::show).put(backup::update).delete(backup::remove),
        )
}

fn routes_4() -> Router<Matrix> {
    Router::new()
        .route(
            "/room_keys/keys",
            put(backup::put_all)
                .get(backup::get_all)
                .delete(backup::delete_all),
        )
        .route(
            "/room_keys/keys/{room}",
            put(backup::put_room)
                .get(backup::get_room)
                .delete(backup::delete_room),
        )
        .route(
            "/room_keys/keys/{room}/{session}",
            put(backup::put_session)
                .get(backup::get_session)
                .delete(backup::delete_session),
        )
        .route("/rooms/{room}/typing/{user}", put(ephemeral::typing))
        .route(
            "/rooms/{room}/receipt/{kind}/{event}",
            post(ephemeral::receipt),
        )
        .route("/rooms/{room}/read_markers", post(ephemeral::read_markers))
        .route(
            "/user/{user}/account_data/{kind}",
            get(ephemeral::get_account_data).put(ephemeral::set_account_data),
        )
        .route(
            "/user/{user}/rooms/{room}/account_data/{kind}",
            get(ephemeral::get_room_account_data).put(ephemeral::set_room_account_data),
        )
        .route("/user/{user}/filter", post(ephemeral::create_filter))
        .route("/user/{user}/filter/{id}", get(ephemeral::get_filter))
        .route("/devices", get(devices::list))
        .route("/delete_devices", post(devices::remove_many))
        .route(
            "/devices/{device_id}",
            get(devices::show)
                .put(devices::rename)
                .delete(devices::remove),
        )
}

fn client() -> Router<Matrix> {
    routes_1()
        .merge(routes_2())
        .merge(routes_3())
        .merge(routes_4())
}

pub fn router(cloud: Cloud, config: MatrixConfig) -> Router {
    serving(Matrix::new(cloud, config))
}

pub fn router_beside(other: &Matrix, config: MatrixConfig) -> Router {
    serving(Matrix::beside(other, config))
}

fn serving(state: Matrix) -> Router {
    state.start_push_gateway();
    Router::new()
        .route("/_matrix/client/versions", get(discovery::versions))
        .route("/.well-known/matrix/client", get(discovery::well_known))
        .route(
            "/_matrix/client/unstable/org.matrix.simplified_msc3575/sync",
            post(sync::sliding_sync),
        )
        .route(
            "/_matrix/client/unstable/org.matrix.msc4186/sync",
            post(sync::sliding_sync),
        )
        .route(
            "/_matrix/media/v3/upload",
            post(media::upload).layer(DefaultBodyLimit::max(media_body_limit())),
        )
        .route(
            "/_matrix/client/v1/media/upload",
            post(media::upload).layer(DefaultBodyLimit::max(media_body_limit())),
        )
        .route("/_matrix/media/v3/config", get(media::config))
        .route("/_matrix/client/v1/media/config", get(media::config))
        .route(
            "/_matrix/client/v1/media/download/{server}/{id}",
            get(media::download),
        )
        .route(
            "/_matrix/client/v1/media/download/{server}/{id}/{name}",
            get(media::download_named),
        )
        .route(
            "/_matrix/client/v1/media/thumbnail/{server}/{id}",
            get(media::thumbnail),
        )
        .nest("/_matrix/client/v3", client())
        .nest("/_matrix/client/r0", client())
        .route("/_matrix/{*rest}", any(misc::unrecognized))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(from_fn(cors))
        .with_state(state)
}

async fn cors(request: Request, next: Next) -> Response {
    let mut response = if request.method() == Method::OPTIONS {
        StatusCode::OK.into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    for (name, value) in [
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (
            header::ACCESS_CONTROL_ALLOW_METHODS,
            "GET, POST, PUT, DELETE, OPTIONS",
        ),
        (
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "Origin, X-Requested-With, Content-Type, Accept, Authorization",
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

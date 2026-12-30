use acloud_platform::MAX_UPLOAD_BYTES;
use laravel::http::middleware::{LimitBody, Throttle, Timeout, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{
    beginning, device_stores, file_opening, plugin_api, plugin_choices, plugin_drive,
    plugin_file_actions, plugin_files, plugin_live, plugin_pages, plugin_reading, plugin_realm,
    plugin_surface, plugin_watch,
};

const MAX_DEVICE_STORES_BODY: usize = 64 * 1024;
const MAX_PLUGIN_BODY: usize = 256 * 1024;
const MAX_SNAPSHOT_MEGABYTES: usize = 10;

pub fn stateless(route: &mut Router) {
    route.get(
        "/plugin-assets/{plugin}/{digest}/{variant}/{*path}",
        plugin_surface::asset,
    );
}

pub fn public(route: &mut Router) {
    route.get("/plugin-realm", plugin_realm::show);
    route
        .post("/device-stores", device_stores::show)
        .middleware((
            LimitBody::bytes(MAX_DEVICE_STORES_BODY),
            Throttle::per_minute(300).bucket("device-stores"),
        ));
}

fn pages(route: &mut Router) {
    let throttle = || Throttle::per_minute(600).bucket("plugin-page");
    route.get("/apps/{plugin}/bundle/{file}", plugin_realm::bundle);
    route.get("/apps/{plugin}/logo/{sha256}", plugin_pages::logo);
    route.get(
        "/plugin-surface/{plugin}/{digest}/{surface}",
        plugin_surface::document,
    );
    route.get(
        "/plugin-surface/{plugin}/{digest}/files/{*path}",
        plugin_surface::file,
    );
    route.post("/files/{id}/open", file_opening::open);
    route.post("/files/{id}/new", file_opening::create);
    route.put("/account/openers", file_opening::choose_default);
    given_files(route);
    route
        .post("/account/app-files/{plugin}", plugin_choices::store)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .post(
            "/account/app-files/{plugin}/folders",
            plugin_choices::store_folder,
        )
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .post("/apps/{plugin}/uploads", plugin_files::upload)
        .middleware((
            LimitBody::bytes(usize::try_from(MAX_UPLOAD_BYTES).unwrap_or(usize::MAX)),
            Timeout::none(),
            Throttle::per_minute(120).bucket("plugin-upload"),
        ));
    route
        .get(
            "/apps/{plugin}/files/{viewer}/{presentation}/{blob}",
            plugin_files::show,
        )
        .middleware(ValidateSignature);
    route
        .get(
            "/apps/{plugin}/drive/{viewer}/{presentation}/{node}",
            plugin_drive::show,
        )
        .middleware(ValidateSignature);
    route
        .get(
            "/apps/{plugin}/watch/{viewer}/{about}",
            plugin_watch::stream,
        )
        .middleware((
            ValidateSignature,
            Timeout::none(),
            Throttle::per_minute(120).bucket("plugin-watch"),
        ));
    rooms(route);
    route
        .any("/apps/{plugin}", plugin_pages::root)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .any("/apps/{plugin}/{*path}", plugin_pages::path)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
}

fn given_files(route: &mut Router) {
    let throttle = || Throttle::per_minute(600).bucket("plugin-page");
    route.put("/account/begins", beginning::choose_default);
    route
        .post("/account/app-files/{plugin}/begun", beginning::hand_over)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .post(
            "/account/app-files/{plugin}/begun/back",
            beginning::take_back,
        )
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route.get("/account/app-files", plugin_choices::index);
    route.get("/account/app-files/{plugin}/reading", plugin_reading::show);
    route
        .put(
            "/account/app-files/{plugin}/reading",
            plugin_reading::choose,
        )
        .middleware(throttle());
    route.delete(
        "/account/app-files/{plugin}/reading",
        plugin_reading::destroy,
    );
    route.delete(
        "/account/app-files/{plugin}/{node}",
        plugin_choices::destroy,
    );
    route.get(
        "/account/app-files/{plugin}/{node}",
        plugin_file_actions::show,
    );
    route
        .post(
            "/account/app-files/{plugin}/{node}/name",
            plugin_file_actions::rename,
        )
        .middleware(throttle());
    route
        .post(
            "/account/app-files/{plugin}/{node}/versions/{version}",
            plugin_file_actions::restore,
        )
        .middleware(throttle());
}

fn rooms(route: &mut Router) {
    let limits = || {
        (
            LimitBody::megabytes(MAX_SNAPSHOT_MEGABYTES),
            Throttle::per_minute(1800).bucket("plugin-live"),
        )
    };
    route
        .post("/apps/{plugin}/live/{kind}/{id}/join", plugin_live::join)
        .middleware(limits());
    route
        .post("/apps/{plugin}/live/{kind}/{id}/ops", plugin_live::ops)
        .middleware(limits());
    route
        .post(
            "/apps/{plugin}/live/{kind}/{id}/presence",
            plugin_live::presence,
        )
        .middleware(limits());
    route
        .post(
            "/apps/{plugin}/live/{kind}/{id}/signal",
            plugin_live::signal,
        )
        .middleware(limits());
    route
        .post(
            "/apps/{plugin}/live/{kind}/{id}/snapshot",
            plugin_live::snapshot,
        )
        .middleware(limits());
    route
        .post("/apps/{plugin}/live/{kind}/{id}/leave", plugin_live::leave)
        .middleware(limits());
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

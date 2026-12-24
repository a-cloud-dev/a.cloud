use acloud_core::capabilities::MAX_UPLOAD_BYTES;
use laravel::http::middleware::{LimitBody, Throttle, Timeout, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{
    file_opening, plugin_api, plugin_calls, plugin_choices, plugin_drive, plugin_file_actions,
    plugin_files, plugin_live, plugin_mail, plugin_pages, plugin_realm, plugin_surface,
    plugin_watch,
};
use crate::http::middleware::ensure_calls;

const MAX_PLUGIN_BODY: usize = 256 * 1024;
const MAX_SNAPSHOT_MEGABYTES: usize = 10;

pub fn stateless(route: &mut Router) {
    route.get(
        "/plugin-surface/{plugin}/{digest}/{surface}",
        plugin_surface::document,
    );
    route.get(
        "/plugin-assets/{plugin}/{digest}/{variant}/{*path}",
        plugin_surface::asset,
    );
}

pub fn public(route: &mut Router) {
    route.get("/plugin-realm", plugin_realm::show);
}

fn mail(route: &mut Router) {
    let throttle = || Throttle::per_minute(600).bucket("plugin-page");
    route.get("/plugin-mail/{plugin}/{message}", plugin_mail::show);
    route
        .post(
            "/plugin-mail/{plugin}/{message}/pictures",
            plugin_mail::allow,
        )
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    let fetches = || Throttle::per_minute(600).bucket("mail-pictures");
    route
        .get(
            "/plugin-mail/{plugin}/{message}/pictures/{index}",
            plugin_mail::picture,
        )
        .middleware(fetches());
    route
        .get(
            "/plugin-mail/{plugin}/{message}/parts/{index}",
            plugin_mail::part,
        )
        .middleware(fetches());
}

fn calls(route: &mut Router) {
    let limits = || {
        (
            LimitBody::bytes(MAX_PLUGIN_BODY),
            Throttle::per_minute(60).bucket("plugin-call"),
        )
    };
    route.middleware(ensure_calls).group(|route| {
        route
            .post("/plugin-calls/{plugin}", plugin_calls::store)
            .middleware(limits());
        route
            .delete("/plugin-calls/{plugin}/{room}", plugin_calls::destroy)
            .middleware(limits());
    });
}

fn pages(route: &mut Router) {
    let throttle = || Throttle::per_minute(600).bucket("plugin-page");
    route.get("/apps/{plugin}/bundle/{file}", plugin_realm::bundle);
    route.get("/apps/{plugin}/logo/{sha256}", plugin_pages::logo);
    route.post("/files/{id}/open", file_opening::open);
    route.post("/files/{id}/new", file_opening::create);
    route.put("/account/openers", file_opening::choose_default);
    given_files(route);
    route
        .post("/apps/{plugin}/choices", plugin_choices::store)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .post(
            "/apps/{plugin}/choices/folders",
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
    route.get("/account/app-files", plugin_choices::index);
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
    mail(route);
    calls(route);

    let throttle = || Throttle::per_minute(600).bucket("plugin-api");
    route
        .any("/plugins/{plugin}/api", plugin_api::root)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
    route
        .any("/plugins/{plugin}/api/{*path}", plugin_api::path)
        .middleware((LimitBody::bytes(MAX_PLUGIN_BODY), throttle()));
}

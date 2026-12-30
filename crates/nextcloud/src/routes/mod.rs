use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::guard::AppPasswords;
use crate::handlers::{
    app_password, autocomplete, avatar, capabilities, groupfolders, login_flow, notifications,
    preview, sharees, shares, status, unified_search, user, webfinger,
};
use crate::own_site::refuse_writes_of_other_sites;
use crate::search_limit::limit_searches;

const OCS_ROOTS: [&str; 4] = [
    "/ocs/v1.php",
    "/ocs/v2.php",
    "/index.php/ocs/v1.php",
    "/index.php/ocs/v2.php",
];
const PLAIN_ROOTS: [&str; 2] = ["", "/index.php"];

pub fn routes(route: &mut Router) {
    for root in PLAIN_ROOTS {
        route.prefix(root).group(plain);
    }
    for root in OCS_ROOTS {
        route
            .prefix(root)
            .middleware(refuse_writes_of_other_sites)
            .group(ocs);
    }
    route.get("/.well-known/webfinger", webfinger::show);
}

fn plain(route: &mut Router) {
    route.get("/status.php", status::show);
    route.get("/204", status::reachable);
    route
        .post("/login/v2", login_flow::store)
        .middleware(Throttle::per_minute(60).bucket("login-flow"));
    route
        .post("/login/v2/poll", login_flow::poll)
        .middleware(Throttle::per_minute(120).bucket("login-flow-poll"));
    route.get("/avatar/{user}/{size}", avatar::show);
    route
        .middleware(Authenticate::via::<AppPasswords>())
        .group(|route| {
            route.get("/core/preview", preview::show);
            route.get("/core/preview.png", preview::show);
        });
}

fn ocs(route: &mut Router) {
    route.get("/cloud/capabilities", capabilities::show);
    route
        .middleware(Authenticate::via::<AppPasswords>())
        .group(|route| {
            route.get("/cloud/user", user::show);
            route.get("/cloud/users/{login}", user::lookup);
            route.get("/core/getapppassword", app_password::show);
            route.delete("/core/apppassword", app_password::destroy);
            route.get("/core/autocomplete/get", autocomplete::show);
            route.get("/apps/files_sharing/api/v1/sharees", sharees::index);
            route.get("/apps/files_sharing/api/v1/shares", shares::index);
            route.post("/apps/files_sharing/api/v1/shares", shares::store);
            route.get("/apps/files_sharing/api/v1/shares/{id}", shares::show);
            route.put("/apps/files_sharing/api/v1/shares/{id}", shares::update);
            route.delete("/apps/files_sharing/api/v1/shares/{id}", shares::destroy);
            route.get("/search/providers", unified_search::providers);
            route
                .get("/search/providers/{provider}/search", unified_search::show)
                .middleware(limit_searches);
            route.get("/apps/groupfolders/folders", groupfolders::index);
            route.post("/apps/groupfolders/folders", groupfolders::store);
            route.get("/apps/groupfolders/folders/{id}", groupfolders::show);
            route.delete("/apps/groupfolders/folders/{id}", groupfolders::destroy);
            route.post(
                "/apps/groupfolders/folders/{id}/mountpoint",
                groupfolders::rename,
            );
            route.post("/apps/groupfolders/folders/{id}/quota", groupfolders::quota);
            route.post(
                "/apps/groupfolders/folders/{id}/groups",
                groupfolders::add_group,
            );
            route.post(
                "/apps/groupfolders/folders/{id}/groups/{group}",
                groupfolders::set_permissions,
            );
            route.delete(
                "/apps/groupfolders/folders/{id}/groups/{group}",
                groupfolders::remove_group,
            );
            route.get(
                "/apps/notifications/api/v2/notifications",
                notifications::index,
            );
            route.get(
                "/apps/notifications/api/v1/notifications",
                notifications::index,
            );
        });
}

use acloud_nextcloud::AppPasswords;
use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::nextcloud::{preview, shares};

const OCS_ROOTS: [&str; 4] = [
    "/ocs/v1.php",
    "/ocs/v2.php",
    "/index.php/ocs/v1.php",
    "/index.php/ocs/v2.php",
];
const PLAIN_ROOTS: [&str; 2] = ["", "/index.php"];

pub fn routes(route: &mut Router) {
    for root in PLAIN_ROOTS {
        route
            .prefix(root)
            .middleware(Authenticate::via::<AppPasswords>())
            .group(previews);
    }
    for root in OCS_ROOTS {
        route
            .prefix(root)
            .middleware(Authenticate::via::<AppPasswords>())
            .group(ocs);
    }
}

fn previews(route: &mut Router) {
    route.get("/core/preview", preview::show);
    route.get("/core/preview.png", preview::show);
}

fn ocs(route: &mut Router) {
    route.get("/apps/files_sharing/api/v1/shares", shares::index);
    route.post("/apps/files_sharing/api/v1/shares", shares::store);
    route.get("/apps/files_sharing/api/v1/shares/{id}", shares::show);
    route.put("/apps/files_sharing/api/v1/shares/{id}", shares::update);
    route.delete("/apps/files_sharing/api/v1/shares/{id}", shares::destroy);
}

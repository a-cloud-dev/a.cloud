use acloud_nextcloud::AppPasswords;
use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::nextcloud::shares;

const OCS_ROOTS: [&str; 4] = [
    "/ocs/v1.php",
    "/ocs/v2.php",
    "/index.php/ocs/v1.php",
    "/index.php/ocs/v2.php",
];

pub fn routes(route: &mut Router) {
    for root in OCS_ROOTS {
        route
            .prefix(root)
            .middleware(Authenticate::via::<AppPasswords>())
            .group(ocs);
    }
}

fn ocs(route: &mut Router) {
    route.get("/apps/files_sharing/api/v1/shares", shares::index);
    route.post("/apps/files_sharing/api/v1/shares", shares::store);
    route.get("/apps/files_sharing/api/v1/shares/{id}", shares::show);
    route.put("/apps/files_sharing/api/v1/shares/{id}", shares::update);
    route.delete("/apps/files_sharing/api/v1/shares/{id}", shares::destroy);
}

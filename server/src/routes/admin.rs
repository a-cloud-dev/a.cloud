use laravel::auth::Authenticate;
use laravel::http::middleware::LimitBody;
use laravel::prelude::*;

use crate::http::handlers::admin as dashboard;
use crate::http::handlers::{
    admin_ai, admin_app_opens, admin_apps, admin_audit, admin_health, admin_invitations,
    admin_network, admin_search, admin_security, admin_sending, admin_settings, admin_sso,
    admin_store, admin_store_registry, admin_users, groups, iam, store, team_folder_groups,
    team_folders, user_deletions, users,
};
use crate::http::middleware::{confirmed, ensure_admin};
use crate::identity::guard::{enrolled, guests_only_visit_pages};
use crate::routes::widening;

pub fn routes(route: &mut Router) {
    let administrators = (
        guests_only_visit_pages,
        Authenticate,
        enrolled,
        ensure_admin,
    );
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(administration);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(administration_sending);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(administration_tenants);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(administration_system);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(key_routes);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(app_pages);
    route.middleware(administrators).group(store_routes);
    for widens in [widening::accounts, widening::instance, widening::apps] {
        route
            .prefix("/admin")
            .middleware(administrators)
            .middleware(confirmed)
            .group(widens);
    }
    route
        .middleware(administrators)
        .middleware(confirmed)
        .group(widening::store);
}

fn app_pages(route: &mut Router) {
    route.get("/apps/{id}", admin_apps::show);
    route.delete("/apps/{id}", admin_apps::remove);
    route.delete(
        "/apps/{id}/data",
        crate::http::handlers::admin_app_data::delete_left,
    );
    route.put("/apps/{id}/opens", admin_app_opens::set);
}

fn store_routes(route: &mut Router) {
    route.get("/store", store::index);
    route.get("/store/apps/{id}", store::show);
    route.get("/store/artwork/{sha256}", store::artwork);
}

fn administration(route: &mut Router) {
    route.get("/", dashboard::home);
    route.get("/users", users::index);
    route.get("/users/{id}", admin_users::show);
    route.delete("/users/{id}/sessions", admin_users::end_sessions);
    route.delete("/users/{id}/sessions/{session}", admin_users::end_session);
    route.delete("/invitations/{id}", admin_invitations::destroy);
    route.get("/permissions", iam::page);
    route.get("/settings", admin_settings::show);
    route.post("/settings/logo", admin_settings::logo_store);
    route.delete("/settings/logo", admin_settings::logo_destroy);
    route.put("/users/{id}", users::update);
    route.put("/users/{id}/suspension", admin_users::suspend);
    route.delete("/users/{id}", users::destroy);
    route.get("/users/{id}/deletion", user_deletions::plan);
    route.delete("/users/{id}/purge", user_deletions::purge);
    route.post("/iam/check", iam::check);
    route.post("/iam/who-can", iam::who_can);
    route.get("/iam/users/{id}/access", iam::what_can);
}

fn administration_sending(route: &mut Router) {
    route.get("/sending", admin_sending::show);
    route.delete("/sending", admin_sending::destroy);
    route.post("/sending/test", admin_sending::test);
}

fn administration_tenants(route: &mut Router) {
    route.get("/groups", groups::index);
    route.post("/groups", groups::store);
    route.get("/groups/{id}", groups::show);
    route.get("/team-folders", team_folders::index);
    route.post("/team-folders", team_folders::store);
    route.put("/team-folders/{id}", team_folders::update);
    route.delete("/team-folders/{id}", team_folders::destroy);
    route.delete("/team-folders/{id}/purge", team_folders::purge);
    route.delete(
        "/team-folders/{id}/groups/{group}",
        team_folder_groups::destroy,
    );
}

fn administration_system(route: &mut Router) {
    route.get("/sso", admin_sso::index);
    route.get("/audit", admin_audit::index);
    route.get("/audit/export", admin_audit::export);
    route.put("/audit/settings", admin_audit::update_settings);
    route.get("/search", admin_search::show);
    route.get("/ai", admin_ai::show);
    route.post("/ai/test", admin_ai::test);
    route.get("/network", admin_network::show);
    route.get("/store", admin_store::index);
    route.post(
        "/store/registries/{id}/sync",
        admin_store_registry::sync_registry,
    );
    route.get("/health", admin_health::show);
    route.delete("/security/sessions", admin_security::end_sessions);
    route.delete("/security/users/{id}/tokens", admin_security::revoke_tokens);
    route.post("/search/backfill", admin_search::backfill);
    route.post("/search/retry", admin_search::retry);
}

fn key_routes(route: &mut Router) {
    route
        .delete(
            "/plugins/{id}/component-keys",
            crate::http::handlers::admin_app_keys::delete_made,
        )
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .delete(
            "/plugins/{id}/component-servers",
            crate::http::handlers::admin_component_servers::remove,
        )
        .middleware(LimitBody::bytes(4 * 1024));
}

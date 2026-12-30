use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::handlers::admin as dashboard;
use crate::http::handlers::{
    admin_ai, admin_allow, admin_app_begins, admin_app_opens, admin_apps, admin_audit,
    admin_health, admin_invitations, admin_network, admin_search, admin_second_factors,
    admin_security, admin_sending, admin_settings, admin_sso, admin_store, admin_store_registry,
    admin_users, group_members, groups, iam, store, store_install, team_folder_groups,
    team_folders, user_deletions, user_passwords, users,
};
use crate::http::middleware::ensure_admin;
use crate::identity::guard::{enrolled, guests_only_visit_pages};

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
        .group(component_routes);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(key_routes);
    route
        .prefix("/admin")
        .middleware(administrators)
        .group(app_pages);
    route.middleware(administrators).group(store_routes);
}

fn takes_long() -> Timeout {
    Timeout::after(10.minutes())
}

fn removes_a_person() -> Timeout {
    Timeout::after(2.minutes())
}

fn app_pages(route: &mut Router) {
    route.get("/apps/{id}", admin_apps::show);
    route.put("/apps/{id}/enabled", admin_apps::set_enabled);
    route
        .delete("/apps/{id}", admin_apps::remove)
        .middleware(takes_long());
    route
        .delete(
            "/apps/{id}/data",
            crate::http::handlers::admin_app_data::delete_left,
        )
        .middleware(takes_long());
    route.put("/apps/{id}/opens", admin_app_opens::set);
    route.put("/apps/{id}/begins", admin_app_begins::set);
    route
        .post("/apps/{id}/version", admin_apps::set_version)
        .middleware(takes_long());
    route
        .post("/apps/{id}/allow", admin_allow::allow)
        .middleware(takes_long());
}

fn store_routes(route: &mut Router) {
    route.get("/store", store::index);
    route.get("/store/apps/{id}", store::show);
    route.get("/store/artwork/{sha256}", store::artwork);
    route
        .post("/store/apps/{id}/install", store_install::install)
        .middleware(LimitBody::bytes(64 * 1024))
        .middleware(takes_long());
}

fn administration(route: &mut Router) {
    route.get("/", dashboard::home);
    route.get("/users", users::index);
    route
        .post("/users/import", admin_users::import)
        .middleware(takes_long());
    route.get("/users/{id}", admin_users::show);
    route.put("/users/{id}/groups", admin_users::set_groups);
    route.delete("/users/{id}/sessions", admin_users::end_sessions);
    route.delete("/users/{id}/sessions/{session}", admin_users::end_session);
    route.post("/invitations", admin_invitations::store);
    route.delete("/invitations/{id}", admin_invitations::destroy);
    route.get("/permissions", iam::page);
    route.get("/settings", admin_settings::show);
    route.put("/settings", admin_settings::update);
    route.post("/settings/logo", admin_settings::logo_store);
    route.delete("/settings/logo", admin_settings::logo_destroy);
    route.post("/users", users::store);
    route.put("/users/{id}", users::update);
    route.put("/users/{id}/suspension", admin_users::suspend);
    route.post("/users/{id}/email-confirmation", admin_users::confirm_email);
    route
        .delete("/users/{id}", users::destroy)
        .middleware(removes_a_person());
    route.get("/users/{id}/deletion", user_deletions::plan);
    route.post("/users/{id}/restore", user_deletions::restore);
    route
        .delete("/users/{id}/purge", user_deletions::purge)
        .middleware(removes_a_person());
    route.put("/users/{id}/password", user_passwords::update);
    route.post("/iam/rules", iam::store);
    route.put("/iam/rules/{id}", iam::update);
    route.delete("/iam/rules/{id}", iam::destroy);
    route.put(
        "/iam/plugin-resources/{id}/manager",
        iam::name_plugin_manager,
    );
    route.post("/iam/check", iam::check);
    route.post("/iam/who-can", iam::who_can);
    route.get("/iam/users/{id}/access", iam::what_can);
}

fn administration_sending(route: &mut Router) {
    route.get("/sending", admin_sending::show);
    route.put("/sending", admin_sending::update);
    route.delete("/sending", admin_sending::destroy);
    route.post("/sending/test", admin_sending::test);
}

fn administration_tenants(route: &mut Router) {
    route.get("/groups", groups::index);
    route.post("/groups", groups::store);
    route.get("/groups/{id}", groups::show);
    route.delete("/groups/{id}", groups::destroy);
    route.put("/groups/{id}/members", group_members::update);
    route.get("/team-folders", team_folders::index);
    route.post("/team-folders", team_folders::store);
    route.put("/team-folders/{id}", team_folders::update);
    route.delete("/team-folders/{id}", team_folders::destroy);
    route.post("/team-folders/{id}/restore", team_folders::restore);
    route
        .delete("/team-folders/{id}/purge", team_folders::purge)
        .middleware(takes_long());
    route.put("/team-folders/{id}/groups", team_folder_groups::update);
    route.delete(
        "/team-folders/{id}/groups/{group}",
        team_folder_groups::destroy,
    );
}

fn administration_system(route: &mut Router) {
    route.get("/sso", admin_sso::index);
    route.post("/sso/providers", admin_sso::store);
    route.put("/sso/providers/{id}", admin_sso::update);
    route.delete("/sso/providers/{id}", admin_sso::destroy);
    route.put("/sso/settings", admin_sso::update_settings);
    route.delete("/users/{id}/second-factor", admin_second_factors::destroy);
    route.get("/audit", admin_audit::index);
    route.get("/audit/export", admin_audit::export);
    route.put("/audit/settings", admin_audit::update_settings);
    route.get("/search", admin_search::show);
    route.get("/ai", admin_ai::show);
    route.put("/ai", admin_ai::update);
    route.post("/ai/test", admin_ai::test);
    route.get("/network", admin_network::show);
    route.put("/network/zones", admin_network::update_zones);
    route.put("/network/policies", admin_network::update_policies);
    route.put("/network/refused", admin_network::update_refused);
    route.get("/store", admin_store::index);
    route.post("/store/registries", admin_store_registry::add_registry);
    route.post(
        "/store/registries/{id}/sync",
        admin_store_registry::sync_registry,
    );
    route.get("/health", admin_health::show);
    route.put("/security/password-policy", admin_security::password_policy);
    route.delete("/security/sessions", admin_security::end_sessions);
    route.delete("/security/users/{id}/tokens", admin_security::revoke_tokens);
    route.put("/search/settings", admin_search::update);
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
        .put(
            "/plugins/{id}/component-secrets",
            crate::http::handlers::admin_component_settings::keep_secret,
        )
        .middleware(LimitBody::bytes(8 * 1024));
}

fn component_routes(route: &mut Router) {
    use crate::http::handlers::admin_components as components;

    route
        .put(
            "/store/registries/{id}/component-trust",
            components::registry_trust,
        )
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .put("/plugins/{id}/component-desired", components::desired_state)
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .put(
            "/plugins/{id}/component-settings",
            crate::http::handlers::admin_component_settings::write,
        )
        .middleware(LimitBody::bytes(64 * 1024));
    route
        .put(
            "/plugins/{id}/component-servers",
            crate::http::handlers::admin_component_servers::approve,
        )
        .middleware(LimitBody::bytes(96 * 1024));
    route
        .put(
            "/plugins/{id}/component-servers/network",
            crate::http::handlers::admin_component_servers::allow,
        )
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .delete(
            "/plugins/{id}/component-servers",
            crate::http::handlers::admin_component_servers::remove,
        )
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .put("/plugins/components/approvals", components::approval)
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .put(
            "/plugins/components/subscriptions",
            components::subscription,
        )
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .put("/plugins/components/grants", components::grant)
        .middleware(LimitBody::bytes(4 * 1024));
    route
        .post("/plugins/components/activate", components::activate)
        .middleware(LimitBody::bytes(64 * 1024))
        .middleware(takes_long());
    route
        .post("/plugins/components/rollback", components::rollback)
        .middleware(LimitBody::bytes(4 * 1024))
        .middleware(takes_long());
}

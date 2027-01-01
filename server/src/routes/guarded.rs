use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::middleware::confirmed;

use crate::http::handlers::{
    admin_ai, admin_allow, admin_app_author, admin_app_begins, admin_app_data, admin_app_keys,
    admin_app_opens, admin_app_reading, admin_apps, admin_audit, admin_component_servers,
    admin_component_settings, admin_components as components, admin_invitations, admin_managers,
    admin_network, admin_search, admin_second_factors, admin_security, admin_sending,
    admin_settings, admin_sso, admin_store_registry, admin_users, group_members, groups, iam,
    store_install, team_folder_groups, team_folders, user_deletions, user_passwords, users,
};

pub fn takes_long() -> Timeout {
    Timeout::after(10.minutes())
}

fn removes_a_person() -> Timeout {
    Timeout::after(2.minutes())
}

pub fn routes(route: &mut Router) {
    route.prefix("/admin").middleware(confirmed).group(accounts);
    route.prefix("/admin").middleware(confirmed).group(instance);
    route.prefix("/admin").middleware(confirmed).group(apps);
    route.prefix("/admin").middleware(confirmed).group(for_good);
    route.prefix("/admin").middleware(confirmed).group(managers);
    route.middleware(confirmed).group(store);
}

fn for_good(route: &mut Router) {
    route
        .delete("/users/{id}", users::destroy)
        .middleware(removes_a_person());
    route
        .delete("/users/{id}/purge", user_deletions::purge)
        .middleware(removes_a_person());
    route
        .delete("/team-folders/{id}/purge", team_folders::purge)
        .middleware(takes_long());
    route.delete("/iam/plugin-resources/{id}", iam::delete_left_thing);
    route
        .delete("/apps/{id}/data", admin_app_data::delete_left)
        .middleware(takes_long());
    route.post("/apps/{id}/author", admin_app_author::answer);
    route.put("/apps/{id}/opens", admin_app_opens::set);
    route.put("/apps/{id}/begins", admin_app_begins::set);
    route.put("/apps/{id}/reading", admin_app_reading::set);
    route.put("/audit/settings", admin_audit::update_settings);
    route.get("/audit/export", admin_audit::export);
    route
        .delete("/plugins/{id}/component-keys", admin_app_keys::delete_made)
        .middleware(LimitBody::bytes(4 * 1024));
}

fn accounts(route: &mut Router) {
    route.post("/users", users::store);
    route
        .post("/users/import", admin_users::import)
        .middleware(takes_long());
    route.put("/users/{id}/groups", admin_users::set_groups);
    route.post("/users/{id}/email-confirmation", admin_users::confirm_email);
    route.post("/users/{id}/restore", user_deletions::restore);
    route.put("/users/{id}/password", user_passwords::update);
    route.delete("/users/{id}/second-factor", admin_second_factors::destroy);
    route.post("/invitations", admin_invitations::store);
    route.delete("/groups/{id}", groups::destroy);
    route.put("/groups/{id}/members", group_members::update);
    route.post("/team-folders/{id}/restore", team_folders::restore);
    route.put("/team-folders/{id}/groups", team_folder_groups::update);
    route.post("/iam/rules", iam::store);
    route.put("/iam/rules/{id}", iam::update);
    route.delete("/iam/rules/{id}", iam::destroy);
    route.put(
        "/iam/plugin-resources/{id}/manager",
        iam::name_plugin_manager,
    );
}

fn instance(route: &mut Router) {
    route.put("/settings", admin_settings::update);
    route.post("/sso/providers", admin_sso::store);
    route.put("/sso/providers/{id}", admin_sso::update);
    route.delete("/sso/providers/{id}", admin_sso::destroy);
    route.put("/sso/settings", admin_sso::update_settings);
    route.put("/security/password-policy", admin_security::password_policy);
    route.put("/network/zones", admin_network::update_zones);
    route.put("/network/policies", admin_network::update_policies);
    route.put("/network/refused", admin_network::update_refused);
    route.put("/search/settings", admin_search::update);
    route.put("/ai", admin_ai::update);
    route.put("/sending", admin_sending::update);
    route.post("/store/registries", admin_store_registry::add_registry);
    route.put(
        "/store/registries/{id}/token",
        admin_store_registry::set_registry_token,
    );
    route.delete(
        "/store/registries/{id}/token",
        admin_store_registry::forget_registry_token,
    );
}

fn apps(route: &mut Router) {
    route.put("/apps/{id}/enabled", admin_apps::set_enabled);
    route
        .post("/apps/{id}/version", admin_apps::set_version)
        .middleware(takes_long());
    route
        .post("/apps/{id}/allow", admin_allow::allow)
        .middleware(takes_long());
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
            admin_component_settings::write,
        )
        .middleware(LimitBody::bytes(64 * 1024));
    route
        .put(
            "/plugins/{id}/component-secrets",
            admin_component_settings::keep_secret,
        )
        .middleware(LimitBody::bytes(8 * 1024));
    route
        .put(
            "/plugins/{id}/component-servers",
            admin_component_servers::approve,
        )
        .middleware(LimitBody::bytes(96 * 1024));
    route
        .put(
            "/plugins/{id}/component-servers/network",
            admin_component_servers::allow,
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

fn managers(route: &mut Router) {
    route.post("/managers/keys", admin_managers::make_key);
    route.put("/managers/keys/{id}/end", admin_managers::end_key);
    route.delete("/managers/{id}/management", admin_managers::end_all);
    route.delete("/managers/{id}/runs/{set}", admin_managers::end_run);
    route.post("/apps/{id}/emergency", admin_managers::stop);
    route.delete("/apps/{id}/emergency", admin_managers::hand_back);
    route.put("/apps/{id}/management", admin_managers::allow_again);
    route.delete("/apps/{id}/management", admin_managers::end);
    route.put(
        "/store/registries/{id}/management",
        admin_managers::allow_source_again,
    );
    route.put("/pools/{id}/management", admin_managers::allow_pool_again);
    route.delete(
        "/store/registries/{id}/management",
        admin_managers::end_source,
    );
}

fn store(route: &mut Router) {
    route
        .post("/store/apps/{id}/install", store_install::install)
        .middleware(LimitBody::bytes(64 * 1024))
        .middleware(takes_long());
}

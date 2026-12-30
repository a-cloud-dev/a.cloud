use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::handlers::{
    about, account_passwords, account_profile, admin_invitations, admin_settings, agent_tokens, ai,
    app_tokens, file_actions, file_activity, file_archive, file_comments, file_content,
    file_locations, file_relocations, file_selections, file_shares, file_suggestions,
    file_thumbnails, file_versions, files, files_home, folder_children, folders, global_search,
    home, login_flows, news_stream, notifications, profile, public_files, public_shares,
    recent_files, search_full, search_results, security, sessions, setup, share_targets,
    shared_files, shares, starred_files, trashed_files, version_content, version_restores,
};
use crate::http::middleware::limit_searches;
use crate::identity::guard::{enrolled, guests_only_visit_pages};
use crate::routes::{admin, identity, plugins};

const LINK_THUMBNAILS_PER_MINUTE: u32 = 1200;

pub fn routes(route: &mut Router) {
    guests(route);
    identity::guests(route);
    identity::open(route);
    public(route);
    plugins::public(route);
    route
        .middleware((guests_only_visit_pages, Authenticate, enrolled))
        .group(|route| {
            identity::authenticated(route);
            route.post("/logout", sessions::destroy);
            route.get("/about/licences/{plugin}/{sha256}", about::app_licences);
            login_flow(route);
            browsing(route);
            streams(route);
            file_actions(route);
            sharing(route);
            account(route);
            plugins::authenticated(route);
        });
    admin::routes(route);
    route.fallback(async || laravel::abort(404));
}

fn guests(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/setup", setup::create);
        route.post("/setup", setup::store);
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
    });
}

fn public(route: &mut Router) {
    route.get("/about", about::show);
    route.get("/about/licences", about::licences);
    route.get("/invite/{token}", admin_invitations::show);
    route.post("/invite/{token}", admin_invitations::accept);
    route.get("/instance/logo", admin_settings::logo_show);
    route.get("/s/{token}", public_shares::show);
    route.get("/s/{token}/folders/{id}", public_shares::folder);
    route.post("/s/{token}/unlock", public_shares::unlock);
    route
        .get("/s/{token}/files/{id}/content", public_files::content)
        .middleware(Timeout::none());
    route
        .get("/s/{token}/files/{id}/thumbnail", public_files::thumbnail)
        .middleware(Throttle::per_minute(LINK_THUMBNAILS_PER_MINUTE).bucket("link-thumbnail"));
}

fn login_flow(route: &mut Router) {
    route.get("/login/flow/{token}", login_flows::show);
    route.post("/login/flow/{token}", login_flows::store);
}

fn browsing(route: &mut Router) {
    route.get("/", home::landing);
    route.get("/home", home::show);
    route.get("/ai/status", ai::status);
    route
        .post("/ai/chat", ai::chat)
        .middleware(Throttle::per_minute(30).bucket("ai-chat"));
    route
        .post("/ai/chat/stream", ai::chat_stream)
        .middleware(Throttle::per_minute(30).bucket("ai-chat"));
    route
        .post("/ai/confirm", ai::confirm)
        .middleware(Throttle::per_minute(30).bucket("ai-confirm"));
    route
        .post("/ai/block/action", ai::block_action)
        .middleware(Throttle::per_minute(30).bucket("ai-block"));
    route
        .get("/search", global_search::index)
        .middleware(limit_searches);
    route
        .get("/search/full", search_full::index)
        .middleware(limit_searches);
    route
        .get("/search/instant", search_full::instant)
        .middleware(limit_searches);
    route
        .get("/search/results", search_full::results)
        .middleware(limit_searches);
    route.get("/files", folders::index);
    route.get("/files/home", files_home::show);
    route.get("/files/folders/{id}", folders::show);
    route.get("/files/folders/{id}/children", folder_children::show);
    route.get("/files/recent", recent_files::index);
    route.get("/files/starred", starred_files::index);
    route.get("/files/shared", shared_files::index);
    route.get("/files/trash", trashed_files::index);
    route.get("/files/search", search_results::index);
    route.get("/files/suggest", file_suggestions::index);
    route.get("/files/locations", file_locations::index);
    route.get("/files/{id}", files::show);
    route.get("/files/{id}/versions", file_versions::index);
    route.get("/files/{id}/comments", file_comments::index);
    route.get("/files/{id}/activity", file_activity::index);
    route.post("/files/{id}/comments", file_comments::store);
    route.delete("/files/{id}/comments/{comment}", file_comments::destroy);
}

fn streams(route: &mut Router) {
    route
        .put("/files", files::store)
        .middleware((LimitBody::none(), Timeout::none()));
    route
        .get("/files/archive", file_archive::show)
        .middleware(Timeout::none());
    route
        .get("/files/{id}/content", file_content::show)
        .middleware(Timeout::none());
    route
        .get("/versions/{id}/content", version_content::show)
        .middleware(Timeout::none());
    route.get("/files/{id}/thumbnail", file_thumbnails::show);
}

fn file_actions(route: &mut Router) {
    route.post("/files/folders", folders::store);
    route.post("/files/select", file_selections::store);
    route.delete("/files/trash", trashed_files::destroy);
    route.post("/files/{id}/relocate", file_relocations::store);
    route.post("/files/actions", file_actions::store);
    route.post("/versions/{id}/restore", version_restores::store);
}

fn sharing(route: &mut Router) {
    route.get("/files/{id}/shares", file_shares::index);
    route.post("/files/{id}/shares", file_shares::store);
    route.put("/shares/{id}", shares::update);
    route.delete("/shares/{id}", shares::destroy);
    route.get("/share-rules", share_targets::rules);
    route.get("/share-targets", share_targets::index);
}

fn account(route: &mut Router) {
    route.get("/account", profile::show);
    route.put("/account/start-page", home::choose);
    route.put("/account/theme", home::choose_theme);
    route.post("/notifications/read", notifications::read);
    route
        .get("/news/stream", news_stream::show)
        .middleware((Timeout::none(), Throttle::per_minute(600).bucket("news")));
    route.get("/account/notifications", notifications::show);
    route.put("/account/notifications", notifications::update);
    route.get("/account/security", security::show);
    route.get("/account/agents", agent_tokens::index);
    route.post("/account/agents", agent_tokens::store);
    route.delete("/account/agents/{id}", agent_tokens::destroy);
    route.get("/account/apps", app_tokens::index);
    route.post("/account/apps", app_tokens::store);
    route.delete("/account/apps/{id}", app_tokens::destroy);
    route.put("/account/password", account_passwords::update);
    route.put("/account/profile", account_profile::update);
    route.put("/account/time-zone", account_profile::keep_first_time_zone);
    route.post("/account/avatar", account_profile::avatar_store);
    route.delete("/account/avatar", account_profile::avatar_destroy);
    route.get("/avatars/{id}", account_profile::avatar_show);
    route.get("/account/export.zip", account_profile::export);
    route.delete("/account", account_profile::destroy);
}

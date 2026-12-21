use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::handlers::{
    account_passwords, account_profile, address_books, admin_invitations, admin_settings,
    agent_tokens, ai, app_tokens, calendar_events, calendar_feeds, calendar_freebusy,
    calendar_page, calendar_search, calendar_settings, calendar_shares, calendars,
    contact_birthdays, contact_shares, contact_transfers, contacts, contacts_page, file_activity,
    file_archive, file_comments, file_content, file_copies, file_relocations, file_restores,
    file_selections, file_shares, file_stars, file_suggestions, file_thumbnails, file_trash,
    file_versions, files, files_home, folder_children, folders, global_search, home, login_flows,
    notifications, office_bytes, office_creations, office_editors, profile, public_files,
    public_shares, recent_files, search_full, search_results, security, sessions, setup,
    share_targets, shared_files, shares, starred_files, trashed_files, version_content,
    version_restores,
};
use crate::http::middleware::ensure_app_enabled;
use crate::identity::guard::bound_session;
use crate::routes::{admin, chat, editing, identity, mail, meet, plugins, projects, wiki};

pub fn routes(route: &mut Router) {
    guests(route);
    identity::guests(route);
    identity::open(route);
    public(route);
    plugins::public(route);
    meet::routes(route);
    chat::routes(route);
    editing::routes(route);
    route
        .middleware((Authenticate, bound_session, ensure_app_enabled))
        .group(|route| {
            identity::authenticated(route);
            route.post("/logout", sessions::destroy);
            login_flow(route);
            browsing(route);
            streams(route);
            file_actions(route);
            office(route);
            sharing(route);
            account(route);
            calendar(route);
            contacts(route);
            wiki::routes(route);
            mail::routes(route);
            plugins::authenticated(route);
            projects::routes(route);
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
    route.get("/invite/{token}", admin_invitations::show);
    route.post("/invite/{token}", admin_invitations::accept);
    route.get("/instance/logo", admin_settings::logo_show);
    route.get("/s/{token}", public_shares::show);
    route.get("/s/{token}/folders/{id}", public_shares::folder);
    route.post("/s/{token}/unlock", public_shares::unlock);
    route
        .get("/s/{token}/files/{id}/content", public_files::content)
        .middleware(Timeout::none());
    route.get("/s/{token}/files/{id}/thumbnail", public_files::thumbnail);
}

fn login_flow(route: &mut Router) {
    route.get("/login/flow/{token}", login_flows::show);
    route.post("/login/flow/{token}", login_flows::store);
}

fn browsing(route: &mut Router) {
    route.get("/", home::landing);
    route.get("/home", home::show);
    route.get("/companion", home::companion);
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
    route.get("/search", global_search::index);
    route.get("/search/full", search_full::index);
    route.get("/search/instant", search_full::instant);
    route.get("/search/results", search_full::results);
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
    route.post(
        "/files/plugin-projects/{plugin}/{editor}",
        crate::http::handlers::plugin_projects::store,
    );
    route.post(
        "/files/tex-projects",
        crate::http::handlers::tex_projects::store,
    );
    route.get(
        "/files/{id}/tex-project",
        crate::http::handlers::tex_projects::show,
    );
    route.post(
        "/files/{id}/tex-project",
        crate::http::handlers::tex_projects::add,
    );
    route.patch(
        "/files/{id}/tex-project",
        crate::http::handlers::tex_projects::rename,
    );
    route.delete(
        "/files/{id}/tex-project",
        crate::http::handlers::tex_projects::destroy,
    );
    route
        .post(
            "/files/{id}/tex-project/compile",
            crate::http::handlers::tex_compile::compile,
        )
        .middleware(laravel::http::middleware::LimitBody::megabytes(9))
        .middleware(Throttle::per_minute(12).bucket("tex-compile"));
    route.post(
        "/files/{id}/tex-project/presence",
        crate::http::handlers::tex_projects::presence,
    );
    route.post("/files/folders", folders::store);
    route.post("/files/select", file_selections::store);
    route.delete("/files/trash", trashed_files::destroy);
    route.post("/files/{id}/relocate", file_relocations::store);
    route.post("/files/{id}/copy", file_copies::store);
    route.put("/files/{id}/star", file_stars::update);
    route.post("/files/{id}/trash", file_trash::store);
    route.post("/files/{id}/restore", file_restores::store);
    route.delete("/files/{id}", files::destroy);
    route.post("/versions/{id}/restore", version_restores::store);
}

fn office(route: &mut Router) {
    route.get("/office/{id}", office_editors::show);
    route.post("/office", office_creations::store);
    route
        .put("/office/{id}/bytes", office_bytes::update)
        .middleware(LimitBody::megabytes(96));
}

fn sharing(route: &mut Router) {
    route.get("/files/{id}/shares", file_shares::index);
    route.post("/files/{id}/shares", file_shares::store);
    route.put("/shares/{id}", shares::update);
    route.delete("/shares/{id}", shares::destroy);
    route.get("/share-targets", share_targets::index);
}

fn account(route: &mut Router) {
    route.get("/account", profile::show);
    route.put("/account/start-page", home::choose);
    route.put("/account/theme", home::choose_theme);
    route.post("/notifications/read", notifications::read);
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
    route.post("/account/avatar", account_profile::avatar_store);
    route.delete("/account/avatar", account_profile::avatar_destroy);
    route.get("/avatars/{id}", account_profile::avatar_show);
    route.get("/account/export.zip", account_profile::export);
    route.delete("/account", account_profile::destroy);
}

fn calendar(route: &mut Router) {
    route.get("/calendar", calendar_page::index);
    route.get("/calendar/calendars", calendars::index);
    route.post("/calendar/calendars", calendars::store);
    route.put("/calendar/calendars/{calendar}", calendars::update);
    route.delete("/calendar/calendars/{calendar}", calendars::destroy);
    route.post("/calendar/subscriptions", calendar_feeds::subscribe);
    route.post(
        "/calendar/calendars/{calendar}/refresh",
        calendar_feeds::refresh,
    );
    route.post(
        "/calendar/calendars/{calendar}/import",
        calendar_feeds::import,
    );
    route.get(
        "/calendar/calendars/{calendar}/export",
        calendar_feeds::export,
    );
    route.get("/calendar/settings", calendar_settings::show);
    route.put("/calendar/settings", calendar_settings::update);
    route.get("/calendar/events", calendar_events::index);
    route.post("/calendar/events", calendar_events::store);
    route.post("/calendar/changes/{id}/undo", calendar_events::undo);
    route.post(
        "/calendar/calendars/{calendar}/events/{uid}/rsvp",
        calendar_events::rsvp,
    );
    route.get("/calendar/freebusy", calendar_freebusy::index);
    route.get("/calendar/search", calendar_search::index);
    route.get(
        "/calendar/calendars/{calendar}/shares",
        calendar_shares::index,
    );
    route.post(
        "/calendar/calendars/{calendar}/shares",
        calendar_shares::store,
    );
    route.put("/calendar/shares/{id}", calendar_shares::update);
    route.delete("/calendar/shares/{id}", calendar_shares::destroy);
    route.put(
        "/calendar/calendars/{calendar}/events/{uid}",
        calendar_events::update,
    );
    route.delete(
        "/calendar/calendars/{calendar}/events/{uid}",
        calendar_events::destroy,
    );
}

fn contacts(route: &mut Router) {
    route.get("/contacts", contacts_page::index);
    route.get("/contacts/books", address_books::index);
    route.post("/contacts/books", address_books::store);
    route.put("/contacts/books/{book}", address_books::update);
    route.delete("/contacts/books/{book}", address_books::destroy);
    route.get("/contacts/cards", contacts::index);
    route.get("/contacts/birthdays", contact_birthdays::index);
    route.post("/contacts/books/{book}/cards", contacts::store);
    route.get("/contacts/books/{book}/cards/{uid}", contacts::show);
    route.put("/contacts/books/{book}/cards/{uid}", contacts::update);
    route.delete("/contacts/books/{book}/cards/{uid}", contacts::destroy);
    route.get("/contacts/books/{book}/cards/{uid}/photo", contacts::photo);
    route.post("/contacts/books/{book}/labels", contacts::relabel);
    route.post("/contacts/books/{book}/merge", contacts::merge);
    route.post("/contacts/changes/{id}/undo", contacts::undo);
    route.get("/contacts/books/{book}/shares", contact_shares::index);
    route.post("/contacts/books/{book}/shares", contact_shares::store);
    route.put("/contacts/shares/{id}", contact_shares::update);
    route.delete("/contacts/shares/{id}", contact_shares::destroy);
    route
        .post("/contacts/books/{book}/import", contact_transfers::import)
        .middleware((
            LimitBody::bytes(contact_transfers::MAX_IMPORT_BYTES),
            Timeout::none(),
        ));
    route.get("/contacts/books/{book}/export", contact_transfers::export);
}

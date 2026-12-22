use laravel::Application;
use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::foundation::Host;
use laravel::inertia;

use crate::config::{CallsConfig, CloudConfig, ClusterConfig};
use crate::http::errors;
use crate::http::middleware::{
    HandleInertiaRequests, audit_trail, audit_trail_stateless, cache_build_assets, compression,
    csp_headers, ensure_zone_access, isolate_plugin_bytes, reload_when_media_changes,
};
use crate::{app_key, routes, services};

laravel::db::migrations!(fn migrations = "database/migrations");

const EXPIRE_REQUESTS_SECONDS: u64 = 300;
const SEARCH_TICK_SECONDS: u64 = 2;
const SESSION_LIFETIME_MINUTES: &str = "10080";

pub fn configure() -> ApplicationBuilder {
    let builder = Application::configure()
        .with_envs(fixed_environment())
        .with_config(identity)
        .with_migrations(migrations())
        .with_services(services::register)
        .with_auth(|auth, _| {
            auth.session::<services::Accounts>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .routes(routes::nextcloud::routes)
                .routes(routes::discovery::routes)
                .routes(routes::identity::stateless)
                .routes(routes::rtc::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let proxies = &config.section::<CloudConfig>().trusted_proxies;
            let _ = middleware.try_trust_proxies(proxies.iter());
            middleware.replace(EncryptCookies::except([services::store::language::COOKIE]));
            middleware
                .append(csp_headers)
                .append(isolate_plugin_bytes)
                .append(laravel::http::layer(compression()))
                .append(cache_build_assets)
                .append(audit_trail_stateless);
            middleware.append(crate::http::middleware::settle_rights);
            middleware.web(|web| {
                web.append(ensure_zone_access);
                web.append(reload_when_media_changes);
                web.append(inertia::middleware(HandleInertiaRequests));
                web.append(audit_trail);
            });
        })
        .with_commands(|commands, _| crate::console::register(commands))
        .with_errors(errors::configure)
        .with_ticks(register_ticks)
        .booted(|container| async move { validate(&container).await });
    services::component_runtime::ComponentRuntime::new().register(builder)
}

fn register_ticks(ticks: &mut laravel::task::Ticks, config: &laravel::config::Config) {
    ticks
        .every(seconds(1), crate::console::plugin_work)
        .name("plugin-work")
        .when(|host| matches!(host, Host::Command(_)));
    let interval = config.section::<CloudConfig>().sweep_interval;
    let cluster = config.section::<ClusterConfig>();
    if cluster.has_any_role(&["worker-storage", "files"]) {
        ticks
            .every(interval, crate::console::sweep)
            .name("sweep-storage")
            .when(|host| matches!(host, Host::Command(_)));
    }
    if cluster.has_any_role(&["worker-chat", "meet", "chat"]) {
        ticks
            .every(
                seconds(EXPIRE_REQUESTS_SECONDS),
                crate::console::expire_requests,
            )
            .name("expire-meeting-requests")
            .when(|host| matches!(host, Host::Command(_)));
        ticks
            .every(seconds(60), crate::console::chat_upkeep)
            .name("chat-upkeep")
            .when(|host| matches!(host, Host::Command(_)));
    }
    if cluster.has_role("worker-search") {
        ticks
            .every(seconds(SEARCH_TICK_SECONDS), crate::console::search_work)
            .name("search-work")
            .when(|host| matches!(host, Host::Command(_)));
    }
    if cluster.has_any_role(&["worker-calendar", "calendar"]) {
        ticks
            .every(seconds(300), crate::console::refresh_feeds)
            .name("calendar-feeds")
            .when(|host| matches!(host, Host::Command(_)));
        ticks
            .every(seconds(60), crate::console::remind_events)
            .name("calendar-reminders")
            .when(|host| matches!(host, Host::Command(_)));
    }
    if cluster.has_any_role(&["worker-projects", "projects"]) {
        ticks
            .every(interval, crate::console::remind_due)
            .name("project-reminders")
            .when(|host| matches!(host, Host::Command(_)));
    }
}

fn seconds(count: u64) -> laravel::time::ExactDuration {
    laravel::time::ExactDuration::from(std::time::Duration::from_secs(count))
}

pub fn create() -> Application {
    configure().create()
}

fn fixed_environment() -> Vec<(&'static str, &'static str)> {
    vec![
        ("APP_ENV", "production"),
        ("SESSION_DRIVER", "database"),
        ("SESSION_TABLE", "laravel.sessions"),
        ("SESSION_COOKIE", "acloud_session"),
        ("SESSION_LIFETIME", SESSION_LIFETIME_MINUTES),
        ("SESSION_SAME_SITE", "lax"),
        ("CACHE_STORE", "database"),
        ("DB_CACHE_TABLE", "laravel.cache"),
        ("DB_CACHE_LOCK_TABLE", "laravel.cache_locks"),
        ("BCRYPT_ROUNDS", "12"),
        ("QUEUE_CONNECTION", "sync"),
    ]
}

fn identity(config: &mut laravel::config::Config, env: &laravel::config::Env) {
    if let Some(name) = env.get::<String>("PRODUCT_NAME") {
        config.app.name = name;
    }
    if config.app.key.is_some() {
        return;
    }
    let Some(data_dir) = env.get::<String>("DATA_DIR") else {
        return;
    };
    if let Ok(key) = app_key::resolve(None, std::path::Path::new(&data_dir)) {
        config.app.key = Some(key);
    }
}

async fn validate(container: &laravel::container::Container) -> laravel::Result<()> {
    let config = container.config();
    let cloud = config.section::<CloudConfig>();
    let mut problems = cloud.problems(&config.app.url);
    problems.extend(config.section::<CallsConfig>().problems());
    problems.extend(config.section::<ClusterConfig>().problems());
    if let Some(key) = &config.app.key {
        if let Err(error) = app_key::resolve(Some(key), &cloud.data_dir) {
            problems.push(error.to_string());
        }
    } else {
        problems.push("APP_KEY is missing and could not be created in DATA_DIR".to_owned());
    }
    if !problems.is_empty() {
        return Err(laravel::Error::msg(format!(
            "invalid configuration:\n  - {}",
            problems.join("\n  - ")
        )));
    }
    Ok(())
}

use acloud_core::servers::Work;
use acloud_nextcloud::NextcloudServiceProvider;
use laravel::Application;
use laravel::config::Env;
use laravel::cookie::EncryptCookies;
use laravel::crypt::{Encrypter, KeyError};
use laravel::foundation::ApplicationBuilder;
use laravel::foundation::Host;
use laravel::inertia;

use crate::config::{CloudConfig, ClusterConfig};
use crate::http::errors;
use crate::http::middleware::{
    HandleInertiaRequests, audit_trail, audit_trail_stateless, cache_build_assets, compression,
    csp_headers, ensure_zone_access, reload_when_media_changes,
};
use crate::identity::guard::{
    every_sign_in_is_listed, only_pages_are_led_back_to, refusals_keep_the_cookies,
};
use crate::{app_key, routes, services};

laravel::db::migrations!(fn migrations = "database/migrations");

const SEARCH_TICK_SECONDS: u64 = 2;
const SEEN_EVERY_SECONDS: u64 = 5;
const STORE_TICK_SECONDS: u64 = 300;
const SESSION_LIFETIME_MINUTES: &str = "10080";
const NO_SERVER: [(&str, &str); 3] = [
    ("APP_ENV", "production"),
    ("DATABASE_URL", "postgres://no-server.invalid/none"),
    ("DATA_DIR", "/nonexistent"),
];
const HOST_SESSION_COOKIE: &str = "__Host-acloud_session";

pub fn configure() -> ApplicationBuilder {
    let builder = Application::configure()
        .with_envs(fixed_environment())
        .with_providers(|providers| {
            providers.add(NextcloudServiceProvider);
        })
        .with_config(identity)
        .with_migrations(migrations())
        .with_services(services::register)
        .with_auth(|auth, _| {
            auth.session::<services::Accounts>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .routes(routes::hooks::routes)
                .routes(routes::manage::routes)
                .routes(routes::identity::stateless)
                .routes(routes::plugins::stateless)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let proxies = &config.section::<CloudConfig>().trusted_proxies;
            let _ = middleware.try_trust_proxies(proxies.iter());
            middleware.replace(EncryptCookies::except([
                crate::support::language::COOKIE,
                crate::support::language::SECURED_COOKIE,
            ]));
            middleware
                .append(csp_headers)
                .append(laravel::http::layer(compression()))
                .append(cache_build_assets)
                .append(audit_trail_stateless);
            middleware.append(crate::http::middleware::settle_rights);
            middleware.web(|web| {
                web.prepend(refusals_keep_the_cookies);
                web.prepend(only_pages_are_led_back_to);
                web.append(every_sign_in_is_listed);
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
    services::component_runtime::register(builder)
}

pub fn configure_without_a_server() -> ApplicationBuilder {
    Application::configure()
        .replace_env(Env::from_iter(NO_SERVER))
        .with_commands(|commands, _| crate::console::register_without_a_server(commands))
}

fn register_ticks(ticks: &mut laravel::task::Ticks, config: &laravel::config::Config) {
    ticks
        .every(seconds(1), crate::console::plugin_work)
        .name("plugin-work")
        .when(|host| matches!(host, Host::Command(_)));
    ticks
        .every(seconds(1), crate::console::app_reading)
        .name("app-reading")
        .when(|host| matches!(host, Host::Command(_)));
    ticks
        .every(seconds(SEEN_EVERY_SECONDS), crate::console::stay)
        .name("stay")
        .when(|host| matches!(host, Host::Command(_)));
    ticks
        .every(seconds(SEEN_EVERY_SECONDS), crate::console::take_over)
        .name("take-over")
        .when(|host| matches!(host, Host::Command(_)));
    let interval = config.section::<CloudConfig>().sweep_interval;
    ticks
        .every(interval, crate::console::sweep)
        .name("sweep-storage")
        .when(works_on(Work::Storage));
    ticks
        .every(seconds(1), crate::console::leaving)
        .name("leaving")
        .when(works_on(Work::Storage));
    ticks
        .every(seconds(2), crate::console::outgoing_messages)
        .name("outgoing-messages")
        .when(works_on(Work::Letters));
    let reads_app_store = config.section::<CloudConfig>().reads_app_store;
    let serves_plugins = serves(&["plugins"]);
    ticks
        .every(seconds(STORE_TICK_SECONDS), crate::console::app_store)
        .name("app-store")
        .immediately()
        .when(move |host| reads_app_store && serves_plugins(host));
    ticks
        .every(seconds(SEARCH_TICK_SECONDS), crate::console::search_work)
        .name("search-work")
        .when(works_on(Work::Search));
}

fn serves(roles: &'static [&'static str]) -> impl Fn(&Host) -> bool + Send + Sync + 'static {
    move |host| {
        let config = laravel::config();
        let cluster = config.section::<ClusterConfig>();
        matches!(host, Host::Command(_)) && cluster.has_any_role(roles)
    }
}

fn works_on(work: Work) -> impl Fn(&Host) -> bool + Send + Sync + 'static {
    move |host| {
        let config = laravel::config();
        let cluster = config.section::<ClusterConfig>();
        matches!(host, Host::Command(_)) && cluster.works_on(work)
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
    services::send_through_relay(&mut config.mail);
    keep_cookies_on_this_host(config);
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

fn keep_cookies_on_this_host(config: &mut laravel::config::Config) {
    if !config.app.url.starts_with("https://") {
        return;
    }
    config.session.cookie = HOST_SESSION_COOKIE.to_owned();
    config.session.secure = Some(true);
    config.session.domain = None;
    "/".clone_into(&mut config.session.path);
}

async fn validate(container: &laravel::container::Container) -> laravel::Result<()> {
    let config = container.config();
    let cloud = config.section::<CloudConfig>();
    let mut problems = cloud.problems(&config.app.url);
    problems.extend(config.section::<ClusterConfig>().problems());
    if let Some(key) = &config.app.key {
        if let Err(error) = app_key::resolve(Some(key), &cloud.data_dir) {
            problems.push(error.to_string());
        }
        if let Err(error @ KeyError::InvalidPreviousKey { .. }) =
            Encrypter::from_config(&config.app)
        {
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

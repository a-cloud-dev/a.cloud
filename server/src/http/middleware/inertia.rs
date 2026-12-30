use std::collections::BTreeMap;
use std::sync::Arc;

use acloud_apps::{DEFAULT_COMPONENT_SCOPE, ServedTable};
use acloud_assistant::settings;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_files::usage;
use acloud_people::profile::avatar_version;
use acloud_runtime::Caller;
use laravel::http::Method;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::{CloudConfig, ClusterConfig};
use crate::http::Result;
use crate::http::handlers::plugin_api::caller;
use crate::http::middleware::zone::{self, ResolvedZone};
use crate::services::component_runtime::Engine;
use crate::services::{beginning, opening};
use crate::support::props::{kept, lazy_page};
use crate::support::{Account, notification_feed, plugin_page, shows_position, views};

const ONE_BADGE: &str = "x-acloud-badge";

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let product = laravel::config()
            .section::<CloudConfig>()
            .product_name
            .clone();
        let account: Option<Account> = request.user().await?;
        let resolved = laravel::resolve::<Cloud>().await?;
        let cloud = Cloud::clone(&resolved);
        let signed_in = account.as_ref().map(|account| account.user.id);
        let language = language_of(request);
        let told_another =
            |account: &&Account| states_a_language(request) && account.user.language != language;
        if let Some(account) = account.as_ref().filter(told_another) {
            cloud
                .profiles
                .remember_language(account.user.id, language)
                .await?;
        }
        let zone = resolved_zone(request, &cloud).await?;
        let access = zone::access_context_view(&zone.snapshot, &zone.trust);
        let caller = account.as_ref().map(|account| caller(account, &zone));
        let password_min_length = acloud_base::passwords::minimum_length();
        let me = me_prop(&cloud, account);

        let mut shared = props! { product, access => access, passwordMinLength => password_min_length, me => me };
        if request.header("x-inertia").is_none() {
            shared = shared.with("language", language);
        }
        let person = Person {
            cloud,
            id: signed_in,
            caller,
            language,
        };
        if let Some(badges) = badges_prop(request, &person) {
            shared = shared.with("badges", badges);
        }
        if let Some(notifications) = notifications_prop(&person) {
            shared = shared.with("notifications", notifications);
        }
        remembered(request, person, shared).await
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

#[derive(Clone)]
struct Person {
    cloud: Cloud,
    id: Option<i64>,
    caller: Option<Caller>,
    language: &'static str,
}

fn me_prop(cloud: &Cloud, account: Option<Account>) -> inertia::Prop {
    let cloud = cloud.clone();
    inertia::lazy(async move || -> laravel::Result<Option<acloud_api::Me>> {
        let Some(account) = account else {
            return Ok(None);
        };
        let user = account.user;
        let mut c = cloud.base.connection().await?;
        let mut used = usage(&mut c, &[user.id]).await?;
        let used = used.remove(&user.id).ok_or(Error::NotFound)?;
        let avatar = avatar_version(&mut c, user.id).await?;

        drop(c);
        let shows_position = shows_position(&cloud).await?;
        Ok(Some(views::me(&user, used, avatar, shows_position)))
    })
}

fn notifications_prop(person: &Person) -> Option<inertia::Prop> {
    let user_id = person.id?;
    let (cloud, language) = (person.cloud.clone(), person.language);
    let feed =
        inertia::defer(async move || notification_feed::feed(&cloud, user_id, language).await);
    Some(feed.once_as(format!("notifications:{user_id}:{language}")))
}

async fn remembered(
    request: &Request,
    person: Person,
    mut shared: Props,
) -> laravel::Result<Props> {
    let listed = Arc::new(opening::AppList::new());
    let files = shows_files(request.path());
    let begins = files || shows_an_app(request.path());
    let Some(user_id) = person.id else {
        let cloud = person.cloud;
        shared.extend(lazy_page(&["instance", "aiEnabled"], async move {
            start_data(&cloud, None).await
        }));
        return Ok(shared);
    };
    if !shows_a_whole_page(request) {
        return Ok(on_request(
            person,
            user_id,
            &listed,
            (files, begins),
            shared,
        ));
    }
    let (start, apps) = tokio::try_join!(
        start_of(&person.cloud, Some(user_id)),
        app_list(&person, &listed),
    )?;
    let mut shared = shared
        .with("aiEnabled", start.has_ai)
        .with("instance", kept("instance", start.instance)?)
        .with("installedApps", kept("installedApps", apps)?)
        .with("preferences", kept("preferences", start.preferences)?);
    if files {
        let openers = openers_of(&person, user_id, &listed).await?;
        shared = shared.with("openers", kept("openers", openers)?);
    }
    if begins {
        let begins = begins_of(&person, user_id, &listed).await?;
        shared = shared.with("begins", kept("begins", begins)?);
    }
    Ok(shared)
}

fn on_request(
    person: Person,
    user_id: i64,
    listed: &Arc<opening::AppList>,
    (files, begins): (bool, bool),
    shared: Props,
) -> Props {
    let (cloud, for_apps) = (person.cloud.clone(), person.clone());
    let apps_listed = Arc::clone(listed);
    let mut shared = shared.with(
        "installedApps",
        inertia::lazy(async move || app_list(&for_apps, &apps_listed).await),
    );
    shared.extend(lazy_page(
        &["instance", "aiEnabled", "preferences"],
        async move { start_data(&cloud, Some(user_id)).await },
    ));
    if begins {
        let (person, listed) = (person.clone(), Arc::clone(listed));
        shared = shared.with(
            "begins",
            inertia::lazy(async move || begins_of(&person, user_id, &listed).await),
        );
    }
    if files {
        let listed = Arc::clone(listed);
        shared = shared.with(
            "openers",
            inertia::lazy(async move || openers_of(&person, user_id, &listed).await),
        );
    }
    shared
}

async fn app_list(
    person: &Person,
    listed: &opening::AppList,
) -> laravel::Result<Vec<acloud_api::InstalledApp>> {
    opening::app_list(
        &person.cloud,
        person.caller.clone(),
        listed,
        person.language,
    )
    .await
}

async fn openers_of(
    person: &Person,
    user_id: i64,
    listed: &opening::AppList,
) -> laravel::Result<acloud_api::Openers> {
    opening::shared(
        &person.cloud,
        person.caller.clone(),
        Some(user_id),
        listed,
        person.language,
    )
    .await
}

struct Start {
    instance: acloud_api::InstanceInfo,
    preferences: acloud_api::Preferences,
    has_ai: bool,
}

async fn begins_of(
    person: &Person,
    user_id: i64,
    listed: &opening::AppList,
) -> laravel::Result<acloud_api::Begins> {
    let (cloud, caller) = (&person.cloud, person.caller.clone());
    beginning::shared(cloud, caller, user_id, listed, person.language).await
}

async fn start_of(cloud: &Cloud, person: Option<i64>) -> laravel::Result<Start> {
    let found = cloud.instance.start(person, settings::SETTINGS_KEY).await?;
    Ok(Start {
        instance: acloud_api::InstanceInfo {
            name: found.instance.name,
            language: found.instance.language,
            logo_version: found.instance.logo_version,
        },
        preferences: acloud_api::Preferences { theme: found.theme },
        has_ai: settings::read(found.setting.as_deref()).enabled,
    })
}

async fn start_data(cloud: &Cloud, person: Option<i64>) -> Result<Value> {
    let start = start_of(cloud, person).await?;
    Ok(json!({
        "instance": start.instance,
        "aiEnabled": start.has_ai,
        "preferences": start.preferences,
    }))
}

fn badges_prop(request: &Request, person: &Person) -> Option<inertia::Prop> {
    let caller = person.caller.clone()?;
    let cloud = person.cloud.clone();
    let only = request.header(ONE_BADGE).map(str::to_owned);
    let counted =
        inertia::defer(async move || app_badges(&cloud, caller.clone(), only.clone()).await);
    Some(counted.once().deep_merge())
}

async fn served_apps(cloud: &Cloud) -> laravel::Result<Arc<ServedTable>> {
    let table = cloud.served.table(DEFAULT_COMPONENT_SCOPE).await;
    table.map_err(|error| laravel::Error::new(500, error))
}

async fn app_badges(
    cloud: &Cloud,
    caller: Caller,
    only: Option<String>,
) -> laravel::Result<BTreeMap<String, u32>> {
    let none = BTreeMap::new();
    let served = served_apps(cloud).await?;
    if served.pages.is_empty() {
        return Ok(none);
    }
    let runtime = laravel::resolve::<Engine>().await?;
    let counted = async {
        let flight = runtime.flight().await?;
        flight.badges(&caller, only.as_deref()).await
    };
    match counted.await {
        Ok(counted) => Ok(counted),
        Err(error) => {
            tracing::error!(?error, "the apps show no numbers");
            Ok(none)
        }
    }
}

pub(crate) fn language_of(request: &Request) -> &'static str {
    plugin_page::language(request.header("cookie"), request.header("accept-language"))
}

fn states_a_language(request: &Request) -> bool {
    request.header("accept-language").is_some()
        || request
            .header("cookie")
            .is_some_and(|cookies| cookies.contains("acloud.locale="))
}

fn shows_a_whole_page(request: &Request) -> bool {
    let asks_for_a_document = request
        .header("accept")
        .is_none_or(|accepted| accepted.contains("text/html"));
    request.method() == Method::GET
        && request.header("x-plugin-call").is_none()
        && request.header("x-inertia-partial-component").is_none()
        && (request.header("x-inertia").is_some() || asks_for_a_document)
}

fn shows_files(path: &str) -> bool {
    path == "/files" || path.starts_with("/files/") || path == "/account/app-files"
}

fn shows_an_app(path: &str) -> bool {
    path.starts_with("/apps/")
}

pub(crate) async fn resolved_zone(
    request: &Request,
    cloud: &Cloud,
) -> laravel::Result<ResolvedZone> {
    if let Some(resolved) = request.extension::<ResolvedZone>() {
        return Ok(resolved.clone());
    }
    let cluster = laravel::config().section::<ClusterConfig>().clone();
    let (snapshot, trust) = zone::resolve_request_trust(request, cloud, &cluster).await?;
    let origin = zone::origin_of(request, &cluster);
    Ok(ResolvedZone {
        snapshot,
        trust,
        origin,
    })
}

pub(crate) async fn installed_apps(
    cloud: &Cloud,
    caller: Option<Caller>,
    language: &'static str,
) -> laravel::Result<Vec<acloud_api::InstalledApp>> {
    let Some(caller) = caller else {
        return Ok(Vec::new());
    };
    let served = served_apps(cloud).await?;
    if served.pages.is_empty() {
        return Ok(Vec::new());
    }
    let runtime = laravel::resolve::<Engine>().await?;
    let flight = match runtime.flight().await {
        Ok(flight) => flight,
        Err(error) => {
            tracing::error!(?error, "the plugins are missing from the launcher");
            return Ok(Vec::new());
        }
    };
    let mut apps = Vec::new();
    for page in &served.pages {
        if flight.may_open(&caller, page).await {
            apps.extend(plugin_page::app(page, language));
        }
    }
    Ok(apps)
}

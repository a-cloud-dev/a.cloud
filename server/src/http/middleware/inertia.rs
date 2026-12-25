use std::collections::BTreeMap;
use std::sync::Arc;

use acloud_core::Cloud;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_runtime::Caller;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::config::{CloudConfig, ClusterConfig};
use crate::http::handlers::plugin_api::caller;
use crate::http::middleware::zone::{self, ResolvedZone};
use crate::services::component_runtime::ComponentRuntime;
use crate::services::opening;
use crate::support::{Account, notification_feed, plugin_page, views};

const ONE_BADGE: &str = "x-acloud-badge";

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let product = laravel::config()
            .section::<CloudConfig>()
            .product_name
            .clone();
        let account: Option<Account> = request.user().await?;
        let cloud = laravel::resolve::<Cloud>().await?;
        let signed_in = account.as_ref().map(|account| account.user.id);
        let language = language_of(request);
        if let Some(user_id) = signed_in.filter(|_| states_a_language(request)) {
            cloud.profiles.remember_language(user_id, language).await?;
        }
        let feed_cloud = cloud.clone();
        let notifications = inertia::defer(
            async move || -> laravel::Result<Option<acloud_api::NotificationFeed>> {
                match signed_in {
                    Some(user_id) => Ok(Some(
                        notification_feed::feed(&feed_cloud, user_id, language).await?,
                    )),
                    None => Ok(None),
                }
            },
        );

        let preferences = preferences_prop(&cloud, signed_in);
        let zone = resolved_zone(request, &cloud).await?;
        let access = zone::access_context_view(&zone.snapshot, &zone.trust);
        let caller = account.as_ref().map(|account| caller(account, &zone));
        let listed = Arc::new(opening::AppList::new());
        let openers = openers_prop(request, &cloud, caller.clone(), signed_in, &listed);
        let caller_of_badges = caller.clone();
        let apps_cloud = cloud.clone();
        let installed_apps = inertia::lazy(async move || {
            opening::app_list(&apps_cloud, caller.clone(), &listed, language).await
        });
        let me_cloud = cloud.clone();
        let me = inertia::lazy(async move || -> laravel::Result<Option<acloud_api::Me>> {
            let Some(account) = account else {
                return Ok(None);
            };
            let user_id = account.user.id;
            let (usage, zone, avatar) = tokio::try_join!(
                me_cloud.files.usage(user_id),
                me_cloud.profiles.time_zone(user_id),
                me_cloud.profiles.avatar_version(user_id),
            )?;

            Ok(Some(views::me(&account.user, usage, zone, avatar)))
        });

        let badges = badges_prop(request, &cloud, caller_of_badges);

        let ai_enabled = crate::ai::settings::load(&cloud).await.enabled;
        let instance = inertia::lazy(async move || instance_info(&cloud).await);
        let password_min_length = acloud_core::users::minimum_password_length();

        let mut shared = props! { product, aiEnabled => ai_enabled, access => access, installedApps => installed_apps, instance => instance, passwordMinLength => password_min_length, me => me, notifications => notifications, preferences => preferences };
        if let Some(badges) = badges {
            shared = shared.with("badges", badges);
        }
        if let Some(openers) = openers {
            shared = shared.with("openers", openers);
        }
        Ok(shared)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

fn preferences_prop(cloud: &Cloud, person: Option<i64>) -> inertia::Prop {
    let cloud = cloud.clone();
    inertia::lazy(
        async move || -> laravel::Result<Option<acloud_api::Preferences>> {
            match person {
                Some(user_id) => Ok(Some(acloud_api::Preferences {
                    theme: cloud.home.theme(user_id).await?,
                })),
                None => Ok(None),
            }
        },
    )
}

fn badges_prop(request: &Request, cloud: &Cloud, caller: Option<Caller>) -> Option<inertia::Prop> {
    let caller = caller?;
    let cloud = cloud.clone();
    let only = request.header(ONE_BADGE).map(str::to_owned);
    let counted =
        inertia::defer(async move || app_badges(&cloud, caller.clone(), only.clone()).await);
    Some(counted.once().deep_merge())
}

async fn app_badges(
    cloud: &Cloud,
    caller: Caller,
    only: Option<String>,
) -> laravel::Result<BTreeMap<String, u32>> {
    let none = BTreeMap::new();
    let pages = cloud
        .plugins
        .live_component_pages(DEFAULT_COMPONENT_SCOPE)
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
    if pages.is_empty() {
        return Ok(none);
    }
    let runtime = laravel::resolve::<ComponentRuntime>().await?;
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

fn openers_prop(
    request: &Request,
    cloud: &Cloud,
    caller: Option<Caller>,
    person: Option<i64>,
    listed: &Arc<opening::AppList>,
) -> Option<inertia::Prop> {
    let language = language_of(request);
    shows_files(request.path()).then(|| {
        let (cloud, listed) = (cloud.clone(), Arc::clone(listed));
        inertia::lazy(async move || {
            opening::shared(&cloud, caller.clone(), person, &listed, language).await
        })
    })
}

fn language_of(request: &Request) -> &'static str {
    plugin_page::language(request.header("cookie"), request.header("accept-language"))
}

fn states_a_language(request: &Request) -> bool {
    request.header("accept-language").is_some()
        || request
            .header("cookie")
            .is_some_and(|cookies| cookies.contains("acloud.locale="))
}

fn shows_files(path: &str) -> bool {
    path == "/files" || path.starts_with("/files/") || path == "/account/app-files"
}

async fn resolved_zone(request: &Request, cloud: &Cloud) -> laravel::Result<ResolvedZone> {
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
    let pages = cloud
        .plugins
        .live_component_pages(DEFAULT_COMPONENT_SCOPE)
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let runtime = laravel::resolve::<ComponentRuntime>().await?;
    let flight = match runtime.flight().await {
        Ok(flight) => flight,
        Err(error) => {
            tracing::error!(?error, "the plugins are missing from the launcher");
            return Ok(Vec::new());
        }
    };
    let mut apps = Vec::new();
    for page in pages {
        if flight.may_open(&caller, &page).await {
            apps.extend(plugin_page::app(page, language));
        }
    }
    Ok(apps)
}

async fn instance_info(cloud: &Cloud) -> laravel::Result<acloud_api::InstanceInfo> {
    let found = cloud
        .instance
        .read()
        .await
        .map_err(|error| laravel::Error::new(500, error))?;

    Ok(acloud_api::InstanceInfo {
        name: found.name,
        language: found.language,
        logo_version: found.logo_version,
    })
}

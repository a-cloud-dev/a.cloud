use acloud_core::Cloud;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::config::{CallsConfig, CloudConfig, ClusterConfig};
use crate::http::handlers::plugin_api::caller;
use crate::http::middleware::zone;
use crate::services::component_runtime::{ComponentRuntime, RuntimeFailure};
use crate::support::{Account, notification_feed, suite, views};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let product = laravel::config()
            .section::<CloudConfig>()
            .product_name
            .clone();
        let calls = laravel::config().section::<CallsConfig>().enabled();
        let account: Option<Account> = request.user().await?;
        let cloud = laravel::resolve::<Cloud>().await?;
        let signed_in = account.as_ref().map(|account| account.user.id);
        let feed_cloud = cloud.clone();
        let notifications = inertia::defer(
            async move || -> laravel::Result<Option<acloud_api::NotificationFeed>> {
                match signed_in {
                    Some(user_id) => Ok(Some(notification_feed::feed(&feed_cloud, user_id).await?)),
                    None => Ok(None),
                }
            },
        );
        let badges_cloud = cloud.clone();
        let badges = inertia::defer(
            async move || -> laravel::Result<Option<acloud_api::SuiteBadges>> {
                match signed_in {
                    Some(user_id) => Ok(Some(suite::badges(&badges_cloud, user_id).await)),
                    None => Ok(None),
                }
            },
        );

        let preferences_cloud = cloud.clone();
        let preferences = inertia::lazy(
            async move || -> laravel::Result<Option<acloud_api::Preferences>> {
                match signed_in {
                    Some(user_id) => Ok(Some(acloud_api::Preferences {
                        theme: preferences_cloud.home.theme(user_id).await?,
                    })),
                    None => Ok(None),
                }
            },
        );
        let installed_apps = installed_apps(request, account.as_ref()).await?;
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

        let ai_enabled = crate::ai::settings::load(&cloud).await.enabled;
        let access = access_context(request, &cloud).await?;
        let instance = inertia::lazy(async move || instance_info(&cloud).await);
        let password_min_length = acloud_core::users::minimum_password_length();

        Ok(
            props! { product, calls, aiEnabled => ai_enabled, access => access, installedApps => installed_apps, instance => instance, passwordMinLength => password_min_length, me => me, notifications => notifications, badges => badges, preferences => preferences },
        )
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

async fn installed_apps(
    request: &Request,
    account: Option<&Account>,
) -> laravel::Result<Vec<acloud_api::InstalledApp>> {
    let (Some(account), Some(zone)) = (account, request.extension::<zone::ResolvedZone>()) else {
        return Ok(Vec::new());
    };
    let runtime = laravel::resolve::<ComponentRuntime>().await?;
    let found = async {
        runtime
            .flight()
            .await?
            .installed_apps(&caller(account, zone))
            .await
    };
    Ok(match found.await {
        Ok(apps) => apps,
        Err(RuntimeFailure::NotServing | RuntimeFailure::Stopped) => Vec::new(),
        Err(error) => {
            tracing::warn!(%error, "the installed apps cannot be listed");
            Vec::new()
        }
    })
}

async fn access_context(
    request: &Request,
    cloud: &Cloud,
) -> laravel::Result<acloud_api::AccessContextView> {
    let (snapshot, trust) = if let Some(resolved) = request.extension::<zone::ResolvedZone>() {
        (resolved.snapshot.clone(), resolved.trust.clone())
    } else {
        let cluster = laravel::config().section::<ClusterConfig>().clone();
        zone::resolve_request_trust(request, cloud, &cluster).await?
    };
    Ok(zone::access_context_view(&snapshot, &trust))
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
        disabled_apps: found.disabled_apps,
    })
}

use std::collections::BTreeMap;

use acloud_api::{DeviceSignIn, DeviceStoreApp, DeviceStoreReach, DeviceStoresView};
use acloud_apps::device_store;
use acloud_core::Cloud;
use acloud_core::identity::mark_of;
use laravel::http::Json;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::middleware::inertia::{installed_apps, language_of, resolved_zone};
use crate::identity::login::DEVICE_KEY;
use crate::support::Account;

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    #[validate(max_items(200))]
    sign_ins: Vec<String>,
    #[validate(max_items(200))]
    apps: Vec<String>,
}

pub async fn show(
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Kept>,
) -> Result<Json<DeviceStoresView>> {
    let request = input.request();
    refuse_other_sites(request.headers())?;
    let ended = cloud.identity.sessions.ended(&input.sign_ins).await?;
    let mut apps = BTreeMap::new();
    let mut sign_in = None;
    let token = session.get::<String>(DEVICE_KEY);
    if let (Some(account), Some(token)) = (request.user::<Account>().await?, token) {
        sign_in = Some(DeviceSignIn {
            person: account.user.id,
            mark: mark_of(&token),
        });
        let zone = resolved_zone(request, &cloud).await?;
        let reader = Some(caller(&account, &zone));
        let open = installed_apps(&cloud, reader, language_of(request)).await?;
        for app in &input.apps {
            let is_open = open.iter().any(|one| one.id == *app);
            apps.insert(app.clone(), reach_of(&cloud, app, is_open).await?);
        }
    }
    Ok(Json(DeviceStoresView {
        sign_in,
        ended,
        apps,
    }))
}

async fn reach_of(cloud: &Cloud, app: &str, is_open: bool) -> Result<DeviceStoreApp> {
    let found = device_store(&mut *cloud.connection().await?, app).await?;
    let reach = match &found {
        None => DeviceStoreReach::Gone,
        Some(found) if !found.is_permitted => DeviceStoreReach::Denied,
        Some(_) if is_open => DeviceStoreReach::Open,
        Some(_) => DeviceStoreReach::Off,
    };
    Ok(DeviceStoreApp {
        reach,
        installed: found.map(|found| found.installed_at),
    })
}

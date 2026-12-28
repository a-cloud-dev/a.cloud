use std::collections::BTreeMap;

use acloud_api::{DeviceSignIn, DeviceStoreApp, DeviceStoreReach, DeviceStoresView};
use acloud_apps::installed_app;
use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_core::identity::{mark_of, stays_listed_until};
use laravel::http::Json;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::middleware::inertia::{installed_apps, language_of, resolved_zone};
use crate::identity::login::{DEVICE_KEY, signs_in_before};
use crate::support::Account;

const SURFACE: &str = "acloud:surface";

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
    let now = unix_now();
    let mut standing = cloud.identity.sessions.standing(&input.sign_ins).await?;
    let mut apps = BTreeMap::new();
    let mut sign_in = None;
    let token = session.get::<String>(DEVICE_KEY);
    if let (Some(account), Some(token)) = (request.user::<Account>().await?, token) {
        let person = account.user.id;
        let before = signs_in_before(&session, person);
        standing.extend(
            before
                .into_iter()
                .filter(|one| input.sign_ins.contains(one)),
        );
        sign_in = Some(DeviceSignIn {
            person,
            mark: mark_of(&token),
            kept_until: stays_listed_until(now),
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
        now,
        sign_in,
        standing,
        apps,
    }))
}

async fn reach_of(cloud: &Cloud, app: &str, is_open: bool) -> Result<DeviceStoreApp> {
    let found = installed_app(&mut *cloud.connection().await?, app).await?;
    let holds_the_right = |manifest: &serde_json::Value| {
        let scopes = manifest["capabilities"]["scopes"].as_array();
        scopes.is_some_and(|scopes| scopes.iter().any(|scope| scope == SURFACE))
    };
    let installed = found
        .filter(|found| holds_the_right(&found.manifest_json))
        .map(|found| found.installed_at);
    let reach = match (installed, is_open) {
        (None, _) => DeviceStoreReach::Gone,
        (Some(_), true) => DeviceStoreReach::Open,
        (Some(_), false) => DeviceStoreReach::Off,
    };
    Ok(DeviceStoreApp { reach, installed })
}

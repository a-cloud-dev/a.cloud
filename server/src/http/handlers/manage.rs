use acloud_api::{ManageKeyView, ManagerAbility};
use acloud_core::Cloud;
use acloud_people::managers::{Ability, Opened, open_key};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::handlers::admin_managers::ability_view;
use crate::http::{Failure, Result};
use crate::support::by::client;

const WRONG_PER_MINUTE: u32 = 10;

pub(crate) async fn opened(cloud: &Cloud, arrived: &Request) -> Result<Opened> {
    let address = client(arrived).address;
    let bucket = format!("manage-wrong:{}", acloud_base::address_key(&address));
    let limit = Limit::per_minute(WRONG_PER_MINUTE);
    let secret = arrived.bearer_token().unwrap_or_default();
    let mut tx = cloud.base.begin();
    match open_key(&mut tx, secret, &address).await {
        Ok(opened) => {
            tx.commit().await?;
            Ok(opened)
        }
        Err(acloud_base::Error::Unauthorized) => {
            if rate_limit::check(&bucket, limit).await?.is_err() {
                return Err(Failure::from(laravel::abort(429)));
            }
            rate_limit::hit(&bucket, limit).await?;
            tracing::warn!(%address, "a wrong key for the management of apps");
            Err(Failure::from(laravel::abort_with(
                401,
                "this key opens nothing",
            )))
        }
        Err(other) => Err(other.into()),
    }
}

fn abilities(opened: &Opened) -> Vec<ManagerAbility> {
    let known = opened
        .abilities
        .iter()
        .filter_map(|one| one.parse::<Ability>().ok());
    known.map(ability_view).collect()
}

pub(crate) async fn key(cloud: Inject<Cloud>, arrived: Request) -> Result<Json<ManageKeyView>> {
    let opened = opened(&cloud, &arrived).await?;
    Ok(Json(ManageKeyView {
        abilities: abilities(&opened),
        manager: opened.manager_id,
        key: opened.name,
        apps: opened.apps.unwrap_or_default(),
        expires_at: opened.expires_at,
    }))
}

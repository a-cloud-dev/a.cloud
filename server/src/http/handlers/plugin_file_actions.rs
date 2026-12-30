use acloud_base::{Ctx, only};
use acloud_core::Cloud;
use acloud_files::Entry;
use acloud_files::versions::{self, Of};
use acloud_platform::Giving;
use axum::Extension;
use axum::http::HeaderMap;
use laravel::prelude::*;

use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_choices::{gifts, refused};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::{Account, drive, places, views};

#[laravel::input]
#[validate(authenticated)]
pub struct NewName {
    #[validate(required.message("required"), max_length(255).message("max_length::max"))]
    name: String,
}

async fn given(
    cloud: &Cloud,
    account: &Account,
    zone: &ResolvedZone,
    plugin: &str,
    node: i64,
) -> Result<Entry> {
    let caller = caller(account, zone);
    let by = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin,
        person: account.user.id,
    };
    gifts(cloud).for_viewer(by, node).await.map_err(refused)?;
    let entry = drive::entry(cloud, account.user.id, node).await?;
    if entry.node.trashed_at.is_some() {
        return Err(Failure::from(laravel::abort(404)));
    }
    Ok(entry)
}

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, node)): Params<(String, i64)>,
    cloud: Inject<Cloud>,
) -> Result<Json<acloud_api::FileEntry>> {
    let entry = given(&cloud, &account, &zone, &plugin, node).await?;
    let mut shown = [views::file_entry(&entry)];
    places::fill(&cloud, account.user.id, &mut shown).await;
    let [shown] = shown;
    Ok(Json(shown))
}

pub(crate) async fn rename(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, node)): Params<(String, i64)>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewName>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let entry = given(&cloud, &account, &zone, &plugin, node).await?;
    let may_rename = views::file_entry(&entry).can_edit && !entry.is_mount;
    let Some(parent_id) = entry.node.parent_id.filter(|_| may_rename) else {
        return Err(Failure::from(laravel::abort(403)));
    };
    drive::move_to(&cloud, account.user.id, node, (parent_id, &input.name))
        .await
        .map_err(|error| Failure::on_field(error, "name"))?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn restore(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, node, version)): Params<(String, i64, i64)>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    given(&cloud, &account, &zone, &plugin, node).await?;
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let held = only(versions::list(&mut c, &ctx, Of::Ids(&[version])).await?)?;
    drop(c);
    if held.node_id != node {
        return Err(Failure::from(laravel::abort(404)));
    }
    let mut tx = cloud.base.begin();
    versions::restore(&mut tx, &drive::person(&cloud, account.user.id), version).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

use acloud_api::{FileEntry, GivenFileView};
use acloud_core::Cloud;
use acloud_core::capabilities::{Capabilities, CapabilityError, FileGrant, Giving};
use axum::Extension;
use axum::http::HeaderMap;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::props::lazy_page;
use crate::support::{Account, views};

#[laravel::input]
#[validate(authenticated)]
pub struct Choice {
    node: i64,
    write: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewFolderChoice {
    #[validate(required.message("required"), max_length(255).message("max_length::max"))]
    name: String,
    write: bool,
}

pub(crate) fn capabilities(cloud: &Cloud) -> Capabilities {
    Capabilities::new(cloud.db.clone()).with_files(cloud.iam.clone())
}

pub(crate) fn refused(error: CapabilityError) -> Failure {
    let status = match error {
        CapabilityError::Denied => 403,
        CapabilityError::NotFound => 404,
        CapabilityError::Invalid(_) | CapabilityError::Conflict(_) => 422,
        CapabilityError::Limit(_) => 429,
        CapabilityError::Unavailable => 503,
    };
    Failure::from(laravel::abort(status))
}

pub(crate) async fn store(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Choice>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let caller = caller(&account, &zone);
    let by = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    let wanted = FileGrant {
        node: input.node,
        can_write: input.write,
    };
    capabilities(&cloud)
        .give_file(by, wanted)
        .await
        .map_err(refused)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn store_folder(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewFolderChoice>,
) -> Result<Json<FileEntry>> {
    refuse_other_sites(&headers)?;
    let caller = caller(&account, &zone);
    let by = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    let folder = capabilities(&cloud)
        .give_new_folder(by, &input.name, input.write)
        .await
        .map_err(refused)?;
    let folder = cloud.files.find(account.user.id, folder.node.id).await?;
    Ok(Json(views::file_entry(&folder)))
}

pub(crate) async fn index(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/AppFiles",
        lazy_page(
            &["given"],
            given_data(
                Cloud::clone(&cloud),
                caller(&account, &zone),
                account.user.id,
            ),
        ),
    ))
}

async fn given_data(cloud: Cloud, caller: acloud_runtime::Caller, user_id: i64) -> Result<Value> {
    let given: Vec<GivenFileView> = capabilities(&cloud)
        .files_given_by(caller.tenant.as_str(), user_id)
        .await
        .map_err(refused)?
        .into_iter()
        .map(|one| GivenFileView {
            plugin: one.plugin_id,
            node: one.node_id,
            name: one.name,
            is_dir: one.is_dir,
            write: one.can_write,
            given_at: one.given_at,
        })
        .collect();

    Ok(json!({ "given": given }))
}

pub(crate) async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, node)): Params<(String, i64)>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    let caller = caller(&account, &zone);
    let by = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin: &plugin,
        person: account.user.id,
    };
    capabilities(&cloud)
        .take_back_file(by, node)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

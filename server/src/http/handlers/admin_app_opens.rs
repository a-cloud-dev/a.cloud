use std::collections::BTreeSet;

use acloud_api::AdminOpenerView;
use acloud_core::Cloud;
use acloud_core::capabilities::DefaultFor;
use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};
use laravel::prelude::*;

use crate::http::handlers::plugin_choices::{capabilities, refused};
use crate::http::{Failure, Result};
use crate::services::store::catalog;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefaultForAllInput {
    #[validate(required, max_length(16))]
    extension: String,
    is_default: bool,
}

fn extensions(record: &InstalledPlugin) -> BTreeSet<String> {
    catalog::manifest_of(record)
        .map(|manifest| {
            manifest
                .opens
                .into_iter()
                .flat_map(|section| section.extensions)
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
) -> Result<Vec<AdminOpenerView>> {
    let extensions = extensions(record);
    if extensions.is_empty() {
        return Ok(Vec::new());
    }
    let chosen = capabilities(cloud)
        .default_for_all_of(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await
        .map_err(refused)?;
    Ok(extensions
        .into_iter()
        .map(|extension| AdminOpenerView {
            is_default: chosen.contains(&extension),
            extension,
        })
        .collect())
}

pub(crate) async fn set(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<DefaultForAllInput>,
) -> Result<Redirect> {
    let not_found = || Failure::from(laravel::abort(404));
    let record = cloud.plugins.get_plugin(&id).await?.ok_or_else(not_found)?;
    if !extensions(&record).contains(&input.extension) {
        return Err(not_found());
    }
    let wanted = DefaultFor {
        tenant: DEFAULT_COMPONENT_SCOPE,
        person: None,
        extension: &input.extension,
        by: operator.user.id,
    };
    let capabilities = capabilities(&cloud);
    match input.is_default {
        true => capabilities.set_open_default(wanted, &id).await,
        false => capabilities.unset_open_default(wanted, Some(&id)).await,
    }
    .map_err(refused)?;
    Ok(Redirect::back())
}

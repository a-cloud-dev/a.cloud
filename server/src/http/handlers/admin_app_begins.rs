use acloud_api::AdminBeginView;
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};
use acloud_catalog::manifest_of;
use acloud_core::Cloud;
use acloud_platform::{DefaultFor, FileOpeners, Whose, begin_key};
use acloud_plugins::BeginsSection;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::plugin_choices::refused;
use crate::http::{Failure, Result};
use crate::services::beginning::name_of;
use crate::support::{Account, by};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefaultForAllInput {
    #[validate(required, max_length(65))]
    what: String,
    is_default: bool,
}

fn begins(record: &InstalledPlugin) -> Vec<BeginsSection> {
    manifest_of(record)
        .map(|manifest| manifest.begins)
        .unwrap_or_default()
}

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
    language: &str,
) -> Result<Vec<AdminBeginView>> {
    let begins = begins(record);
    if begins.is_empty() {
        return Ok(Vec::new());
    }
    let chosen = FileOpeners::new(cloud.db.clone())
        .for_all_of(DEFAULT_COMPONENT_SCOPE, &record.id)
        .await
        .map_err(refused)?;
    Ok(begins
        .into_iter()
        .map(|one| AdminBeginView {
            is_default: chosen.contains(&begin_key(&one.what)),
            name: name_of(&one.names, language),
            what: one.what,
        })
        .collect())
}

pub(crate) async fn set(
    Authenticated(operator): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<DefaultForAllInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let by = by::person(&cloud, operator.user.id, by::client(&arrived));
    let not_found = || Failure::from(laravel::abort(404));
    let record = acloud_apps::installed_app(&mut *cloud.connection().await?, &id)
        .await?
        .ok_or_else(not_found)?;
    if !begins(&record).iter().any(|one| one.what == input.what) {
        return Err(not_found());
    }
    let key = begin_key(&input.what);
    let wanted = DefaultFor {
        tenant: DEFAULT_COMPONENT_SCOPE,
        whose: Whose::Everyone(&by),
        extension: &key,
    };
    let openers = FileOpeners::new(cloud.db.clone());
    match input.is_default {
        true => openers.set(wanted, &id).await,
        false => openers.unset(wanted, Some(&id)).await,
    }
    .map_err(refused)?;
    Ok(Redirect::back())
}

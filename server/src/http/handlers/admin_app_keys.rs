use acloud_api::{AdminKeyView, AdminSecretView};
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, InstalledPlugin};
use acloud_catalog::manifest_of;
use acloud_core::Cloud;
use acloud_platform::{secrets, servers};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::admin_component_settings::refused;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::services::component_runtime::Engine;
use crate::support::Account;
use crate::support::by;

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct KeyInput {
    #[validate(required)]
    tenant: String,
    #[validate(required)]
    name: String,
}

pub(crate) async fn delete_made(
    Authenticated(operator): Authenticated<Account>,
    Params(plugin): Params<String>,
    runtime: Inject<Engine>,
    input: ValidRequest<KeyInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let changes = runtime.changes(by::operator(&operator, &arrived)).await;
    changes
        .map_err(runtime_failure)?
        .delete_key(&plugin, (&input.tenant, &input.name))
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub(crate) async fn made(
    cloud: &Cloud,
    record: &InstalledPlugin,
    language: &str,
) -> Result<Vec<AdminKeyView>> {
    let manifest = manifest_of(record);
    let keys = secrets::made_by(&mut *cloud.connection().await?, &record.id).await?;
    Ok(keys
        .into_iter()
        .map(|key| {
            let section = manifest
                .as_ref()
                .and_then(|found| found.signing.get(&key.name));
            let said = section.and_then(|one| one.why.get(language).or_else(|| one.why.get("en")));
            AdminKeyView {
                label: said.cloned().unwrap_or_else(|| key.name.clone()),
                tenant: key.tenant,
                name: key.name,
                public: key.public,
                created_at: key.created_at,
            }
        })
        .collect())
}

pub(crate) async fn listed(
    cloud: &Cloud,
    record: &InstalledPlugin,
    language: &str,
) -> Result<(Vec<AdminSecretView>, Vec<String>)> {
    let Some(manifest) = manifest_of(record) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut c = cloud.connection().await?;
    let declared = manifest.secrets.keys().chain(manifest.signing.keys());
    let declared: Vec<&str> = declared.map(String::as_str).collect();
    let at = (DEFAULT_COMPONENT_SCOPE, record.id.as_str());
    let sent_to = secrets::hosts_of(&mut c, at, &declared).await?;
    let typed = manifest
        .secrets
        .into_iter()
        .map(|(name, label)| (name, label, false));
    let typed_signing = manifest.signing.into_iter();
    let typed_signing = typed_signing.filter(|(_, section)| section.kind.is_none());
    let signing = typed_signing.map(|(name, section)| {
        let said = section.why.get(language).or_else(|| section.why.get("en"));
        let label = said.cloned().unwrap_or_else(|| name.clone());
        (name, label, true)
    });
    let secrets = typed
        .chain(signing)
        .map(|(name, label, is_signing)| AdminSecretView {
            sent_to: sent_to.get(&name).cloned(),
            name,
            label,
            is_signing,
        })
        .collect();
    let mut hosts = manifest.capabilities.http;
    let entered = servers::approved(&mut c, (DEFAULT_COMPONENT_SCOPE, &record.id)).await?;
    for server in entered {
        let address = server.authority();
        if !hosts.contains(&address) {
            hosts.push(address);
        }
    }
    Ok((secrets, hosts))
}

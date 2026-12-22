use acloud_core::Cloud;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::RegistryPackageEntry;

use crate::http::handlers::admin_component_views::component_failure;
use crate::http::handlers::admin_store::map_plugin_error;
use crate::http::{Failure, Result};
use crate::services::component_packages::{StagingError, TrustedAuthority, trusted_authority};

pub(super) async fn install_authority(
    cloud: &Cloud,
    registry: &PluginRegistry,
    entry: &RegistryPackageEntry,
    asks_for_more: bool,
) -> Result<Option<TrustedAuthority>> {
    if entry.runtime != "component" {
        return Ok(None);
    }
    if asks_for_more {
        return Err(Failure::invalid(
            "plugin",
            "component installation does not grant capabilities or change zones",
        ));
    }
    trusted_authority(cloud, registry)
        .await
        .map(Some)
        .map_err(failure)
}

pub(super) fn failure(error: StagingError) -> Failure {
    match error {
        StagingError::Package(error) => map_plugin_error(error),
        StagingError::Component(error) => component_failure(error),
        StagingError::Refused(reason) => Failure::invalid("plugin", reason),
    }
}

use acloud_core::Cloud;
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_core::instance::InstanceChange;
use acloud_core::plugins::InstalledPlugin;
use acloud_plugins::PluginManifest;

use crate::http::handlers::admin_store::ConfigInput;
use crate::http::{Failure, Result};
use crate::identity::vault;

pub(super) async fn set_suite_app(
    cloud: &Cloud,
    actor: i64,
    id: &str,
    is_enabled: bool,
) -> Result<()> {
    let current = cloud.instance.read().await?;
    let mut disabled = current.disabled_apps;
    disabled.retain(|entry| entry != id);
    if !is_enabled {
        disabled.push(id.to_owned());
    }
    let change = InstanceChange {
        name: current.name,
        language: current.language,
        start_page: current.start_page,
        disabled_apps: disabled,
        links_enabled: current.links_enabled,
        link_expiry_days: current.link_expiry_days,
        link_password_required: current.link_password_required,
    };
    cloud.instance.update(actor, &change).await?;
    Ok(())
}

pub(super) async fn save_settings(
    cloud: &Cloud,
    record: &InstalledPlugin,
    input: ConfigInput,
) -> Result<()> {
    let manifest: PluginManifest = serde_json::from_value(record.manifest_json.clone())
        .map_err(|error| Failure::invalid("manifest", error.to_string()))?;
    let mut entries = Vec::new();
    for (key, value) in input.values {
        let is_secret = manifest
            .config
            .instance
            .get(&key)
            .is_some_and(|spec| spec.field_type == "secret");
        let stored = if is_secret {
            vault::seal(&value)?
        } else {
            value
        };
        entries.push((key, stored, is_secret));
    }
    let scope_kind = input.scope_kind.as_deref().unwrap_or("instance");
    let scope_id = input.scope_id.as_deref().unwrap_or_default();
    cloud
        .plugins
        .save_configs(
            &record.id,
            scope_kind,
            scope_id,
            &entries,
            &input.clear_secrets,
        )
        .await?;
    if let Some(min_zone_id) = input.min_zone_id {
        update_plugin_zone(
            cloud,
            &record.id,
            min_zone_id,
            input.outside_ui,
            input.mask_metadata,
        )
        .await?;
    }
    Ok(())
}

async fn update_plugin_zone(
    cloud: &Cloud,
    plugin_id: &str,
    min_zone_id: String,
    outside_ui: Option<String>,
    mask_metadata: Option<bool>,
) -> Result<()> {
    let snapshot = cloud.access.snapshot().await?;
    let mut policies: Vec<ExposurePolicy> = snapshot.policies.values().cloned().collect();
    let existing = snapshot
        .policies
        .get(&(TargetKind::Plugin, plugin_id.to_owned()))
        .cloned();
    policies.retain(|p| !(p.target_kind == TargetKind::Plugin && p.target_id == plugin_id));
    policies.push(ExposurePolicy {
        target_kind: TargetKind::Plugin,
        target_id: plugin_id.to_owned(),
        min_zone_id,
        outside_ui: outside_ui
            .as_deref()
            .and_then(OutsideUi::parse)
            .unwrap_or_else(|| existing.as_ref().map_or(OutsideUi::Lock, |p| p.outside_ui)),
        mask_metadata: mask_metadata
            .unwrap_or_else(|| existing.as_ref().is_some_and(|p| p.mask_metadata)),
        allow_cross_zone_write_only: existing
            .as_ref()
            .is_some_and(|p| p.allow_cross_zone_write_only),
    });
    cloud.access.save_policies(&policies).await?;
    Ok(())
}

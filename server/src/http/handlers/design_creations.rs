use acloud_api::{PluginEditorView, PluginSlotMode, ResourceAccess};
use acloud_core::Cloud;
use acloud_plugins::PluginManager;
use axum::Extension;
use laravel::prelude::*;

use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;
use crate::support::office_new::create_file;

pub(super) const PLUGIN: &str = "design";
const EXTENSION: &str = "figcraft";
pub(super) const ENGINE_CAPABILITY: &str = "acloud-design-engine-v1";
const SUFFIX: &str = ".figcraft";
const BLANK_ASSET: &str = "assets/blank.figcraft";
const MAX_BLANK_BYTES: usize = 1024 * 1024;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewDesign {
    #[validate(min_value(1).message("min_value::min"))]
    parent_id: Option<i64>,
    #[validate(max_length(240).message("max_length::max"))]
    name: Option<String>,
}

pub(super) fn is_native_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(SUFFIX)
}

fn design_editor(editor: &PluginEditorView) -> bool {
    editor.plugin_id == PLUGIN
        && editor.id == PLUGIN
        && matches!(editor.mode, PluginSlotMode::Engine)
        && editor.capabilities.iter().any(|value| value == ENGINE_CAPABILITY)
        && matches!(editor.access, ResourceAccess::Available)
        && editor.capabilities.iter().any(|value| value == "edit")
        && editor.extensions.iter().any(|extension| {
            extension.trim_start_matches('.').eq_ignore_ascii_case(EXTENSION)
        })
}

fn filename(name: Option<&str>) -> Result<String> {
    let name = name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Untitled design");
    let leaf = name.strip_suffix('.').unwrap_or(name);
    if leaf.is_empty() || leaf == "." || leaf.contains(['/', '\\']) {
        return Err(Failure::invalid("name", "name_invalid"));
    }
    if is_native_name(leaf) {
        Ok(leaf.to_owned())
    } else {
        Ok(format!("{leaf}{SUFFIX}"))
    }
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<NewDesign>,
) -> Result<Redirect> {
    let editor = manager
        .active_editors(&zone.snapshot, &zone.trust)
        .into_iter()
        .find(design_editor)
        .ok_or_else(|| laravel::abort(404))?;
    let name = filename(input.name.as_deref())?;
    let user = account.user.id;
    let parent_id = match input.parent_id {
        Some(id) => id,
        None => cloud.files.root(user).await?.node.id,
    };
    let bytes = manager
        .read_asset(PLUGIN, &editor.plugin_version, BLANK_ASSET)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "the design starter package is unavailable");
            laravel::abort_with(503, "design_starter_unavailable")
        })?;
    if bytes.len() > MAX_BLANK_BYTES || !bytes.starts_with(b"PK\x03\x04") {
        return Err(laravel::abort_with(503, "design_starter_unavailable").into());
    }
    let entry = create_file(&cloud, user, parent_id, &name, bytes).await?;
    Ok(Redirect::to(format!("/files/{}/edit/{PLUGIN}", entry.node.id)))
}

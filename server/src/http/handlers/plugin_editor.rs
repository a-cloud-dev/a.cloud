use acloud_api::{FileEntry, PluginEditorPageView, PluginSlotMode, ResourceAccess};
use acloud_core::Cloud;
use acloud_core::iam::catalogue::{OFFICE_EDIT, OFFICE_VIEW};
use acloud_core::iam::{Kind as IamKind, Resource};
use acloud_dav::ClientAddress;
use acloud_plugins::PluginManager;
use axum::Extension;
use axum::body::Bytes;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use super::design_creations::{
    ENGINE_CAPABILITY, PLUGIN as DESIGN_PLUGIN, is_native_name as is_native_design,
};
use super::file_content::client_of;
use crate::http::middleware::zone::{self, ResolvedZone};
use crate::http::{Failure, Result};
use crate::support::file_save::{self, Storing};
use crate::support::office_body::require_revision;
use crate::support::office_save::conflict;
use crate::support::{Account, views};

#[laravel::query]
pub struct PluginSaveQuery {
    pub revision: String,
}

fn editor_matches_file(
    extensions: &[String],
    mime_types: &[String],
    name: &str,
    mime: &str,
) -> bool {
    let lower = name.to_ascii_lowercase();
    let ext_ok = extensions.iter().any(|ext| {
        let normalized = ext.to_ascii_lowercase();
        let dot = if normalized.starts_with('.') {
            normalized
        } else {
            format!(".{normalized}")
        };
        lower.ends_with(&dot)
    });
    let mime_ok = mime_types
        .iter()
        .any(|item| item.eq_ignore_ascii_case(mime));
    ext_ok || mime_ok
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params((id, plugin_id)): Params<(i64, String)>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(resolved): Extension<ResolvedZone>,
) -> Result<Response> {
    let user_id = account.user.id;
    let entry = cloud.files.find(user_id, id).await?;
    let node = Resource {
        kind: IamKind::Node,
        id,
    };
    cloud.iam.require(user_id, OFFICE_VIEW, node).await?;
    let can_edit = cloud.iam.decide(user_id, OFFICE_EDIT, node).await?.allowed
        && !cloud.files.is_locked_for(user_id, id).await?;

    let editors = manager.active_editors(&resolved.snapshot, &resolved.trust);
    let editor = editors
        .into_iter()
        .find(|item| {
            item.plugin_id == plugin_id
                && (plugin_id != DESIGN_PLUGIN
                    || (matches!(item.mode, PluginSlotMode::Engine)
                        && item
                            .capabilities
                            .iter()
                            .any(|value| value == ENGINE_CAPABILITY)))
                && (plugin_id != DESIGN_PLUGIN
                    || match item.id.as_str() {
                        "design" => is_native_design(&entry.node.name),
                        "figma-import" => entry.node.name.to_ascii_lowercase().ends_with(".fig"),
                        _ => false,
                    })
                && editor_matches_file(
                    &item.extensions,
                    &item.mime_types,
                    &entry.node.name,
                    &entry.node.mime,
                )
        })
        .ok_or_else(|| Failure::from(laravel::abort(404)))?;

    if let ResourceAccess::ZoneRestricted {
        required_zone,
        zone_label,
    } = editor.access
    {
        return Ok(zone::zone_restricted_response(
            "plugin",
            required_zone,
            zone_label,
        ));
    }

    let can_edit = can_edit && !(plugin_id == DESIGN_PLUGIN && editor.id == "figma-import");
    let design_live = (super::design_live::supports(&editor)
        && is_native_design(&entry.node.name)
        && entry.node.size > 0
        && entry.node.size <= crate::support::design_live::FILE_LIMIT as i64
        && super::design_live::worker_path().is_some())
    .then_some(true);
    let view = PluginEditorPageView {
        file: views::file_entry(&entry),
        parent_id: entry.node.parent_id,
        editor,
        can_edit,
        server_tex: plugin_id == "tex" && super::tex_compile::available(&cloud).await?,
        revision: entry.node.etag.clone(),
        design_live,
    };
    Ok(inertia::render("plugins/Editor", props! { view }).into_response())
}

pub async fn save(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    Query(query): Query<PluginSaveQuery>,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
    body: Bytes,
) -> Result<Json<FileEntry>> {
    require_revision(&query.revision)?;
    let user_id = account.user.id;
    let entry = cloud.files.find(user_id, id).await?;
    let node = Resource {
        kind: IamKind::Node,
        id,
    };
    cloud.iam.require(user_id, OFFICE_EDIT, node).await?;
    if entry.node.etag != query.revision {
        return Err(conflict().into());
    }
    let storing = Storing {
        cloud: &cloud,
        user_id,
        client: client_of(address),
    };
    let written = file_save::store(&storing, &entry, &query.revision, body.to_vec(), true).await?;
    Ok(Json(views::file_entry(&written)))
}

use acloud_api::{
    CreateTexProjectResponse, ResourceAccess, TexPresenceResponse, TexProjectTemplate,
    TexProjectView,
};
use acloud_core::files::Target;
use acloud_core::iam::catalogue::{OFFICE_EDIT, OFFICE_VIEW};
use acloud_core::{Cloud, Error};
use acloud_plugins::PluginManager;
use axum::Extension;
use laravel::prelude::*;

use super::tex_presence;
use super::tex_project_tree::{
    create, ensure_folders, project_of, require_editable_project, resolve_file, resource,
    revisions, segments, view,
};
use super::tex_templates::template;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewProject {
    #[validate(required.message("required"), max_length(250).message("max_length::max"))]
    pub(super) name: String,
    #[validate(required.message("required"))]
    pub(super) template: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AddProjectFile {
    #[validate(required.message("required"), max_length(1000).message("max_length::max"))]
    path: String,
    #[serde(default)]
    text: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ProjectPathInput {
    #[validate(required.message("required"), max_length(1000).message("max_length::max"))]
    path: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RenameProjectFile {
    #[validate(required.message("required"), max_length(1000).message("max_length::max"))]
    path: String,
    #[validate(required.message("required"), max_length(1000).message("max_length::max"))]
    next_path: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct PresenceInput {
    #[validate(required.message("required"), max_length(1000).message("max_length::max"))]
    active_path: String,
    line: u32,
}

pub(super) fn require_plugin(
    manager: &PluginManager,
    zone: &ResolvedZone,
    write: bool,
) -> Result<()> {
    let available = manager
        .active_editors(&zone.snapshot, &zone.trust)
        .into_iter()
        .any(|editor| {
            editor.plugin_id == "tex"
                && (!write || editor.capabilities.iter().any(|c| c == "edit"))
                && matches!(editor.access, ResourceAccess::Available)
        });
    if available {
        Ok(())
    } else {
        Err(laravel::abort(404).into())
    }
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<NewProject>,
) -> Result<Json<CreateTexProjectResponse>> {
    require_plugin(&manager, &zone, true)?;
    let user = account.user.id;
    let name = input.name.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(Failure::invalid("name", "name_invalid"));
    }
    let template_kind = match input.template.as_str() {
        "blank" => TexProjectTemplate::Blank,
        "article" => TexProjectTemplate::Article,
        "journal" => TexProjectTemplate::Journal,
        "thesis" => TexProjectTemplate::Thesis,
        _ => return Err(Failure::invalid("template", "unknown_template")),
    };
    let root = cloud.files.root(user).await?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(root.node.id))
        .await?;
    let tex_id = ensure_folders(&cloud, user, root.node.id, &["TeX"]).await?;
    let project = cloud.files.create_dir(user, tex_id, name).await?;
    let mut main_id = None;
    for (path, text) in template(template_kind, name) {
        let parts = segments(path).ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
        let (filename, folders) = parts
            .split_last()
            .ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
        let parent = ensure_folders(&cloud, user, project.node.id, folders).await?;
        let entry = create(&cloud, user, parent, filename, text.as_bytes()).await?;
        if path == "main.tex" {
            main_id = Some(entry.node.id);
        }
    }
    Ok(Json(CreateTexProjectResponse {
        main_id: main_id.ok_or(Error::NotFound)?,
    }))
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
) -> Result<Json<TexProjectView>> {
    require_plugin(&manager, &zone, false)?;
    let user = account.user.id;
    let entry = cloud.files.find(user, id).await?;
    cloud.iam.require(user, OFFICE_VIEW, resource(id)).await?;
    match project_of(&cloud, user, &entry).await? {
        Some(project) => Ok(Json(view(&cloud, user, &project).await?)),
        None => Ok(Json(TexProjectView {
            name: entry.node.name,
            project_entry: None,
            files: Vec::new(),
        })),
    }
}

pub async fn add(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<AddProjectFile>,
) -> Result<Json<TexProjectView>> {
    require_plugin(&manager, &zone, true)?;
    let user = account.user.id;
    let project = require_editable_project(&cloud, user, id).await?;
    let parts = segments(&input.path).ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
    let (filename, folders) = parts
        .split_last()
        .ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
    let parent = ensure_folders(&cloud, user, project.id, folders).await?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(parent))
        .await?;
    let bytes = input.text.as_deref().unwrap_or_default().as_bytes();
    create(&cloud, user, parent, filename, bytes).await?;
    Ok(Json(view(&cloud, user, &project).await?))
}

pub async fn rename(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<RenameProjectFile>,
) -> Result<Json<TexProjectView>> {
    require_plugin(&manager, &zone, true)?;
    let user = account.user.id;
    let project = require_editable_project(&cloud, user, id).await?;
    if input.path == "main.tex" || input.next_path == "main.tex" {
        return Err(Failure::invalid("path", "cannot_rename_main"));
    }
    let from = segments(&input.path).ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
    let to =
        segments(&input.next_path).ok_or_else(|| Failure::invalid("nextPath", "invalid_path"))?;
    let file = resolve_file(&cloud, user, project.id, &from).await?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(file.node.id))
        .await?;
    let (filename, folders) = to
        .split_last()
        .ok_or_else(|| Failure::invalid("nextPath", "invalid_path"))?;
    let parent_id = ensure_folders(&cloud, user, project.id, folders).await?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(parent_id))
        .await?;
    cloud
        .files
        .relocate(
            user,
            file.node.id,
            Target {
                parent_id,
                name: (*filename).to_owned(),
                is_overwrite: false,
            },
        )
        .await?;
    Ok(Json(view(&cloud, user, &project).await?))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<ProjectPathInput>,
) -> Result<Json<TexProjectView>> {
    require_plugin(&manager, &zone, true)?;
    let user = account.user.id;
    let project = require_editable_project(&cloud, user, id).await?;
    if input.path == "main.tex" {
        return Err(Failure::invalid("path", "cannot_delete_main"));
    }
    let parts = segments(&input.path).ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
    let file = resolve_file(&cloud, user, project.id, &parts).await?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(file.node.id))
        .await?;
    cloud.files.trash(user, file.node.id).await?;
    Ok(Json(view(&cloud, user, &project).await?))
}

pub async fn presence(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<PresenceInput>,
) -> Result<Json<TexPresenceResponse>> {
    require_plugin(&manager, &zone, false)?;
    let user = account.user.id;
    let entry = cloud.files.find(user, id).await?;
    cloud.iam.require(user, OFFICE_VIEW, resource(id)).await?;
    let project = project_of(&cloud, user, &entry)
        .await?
        .ok_or(Error::NotFound)?;
    let display_name = account.user.display_name.clone();
    let collaborators = tex_presence::heartbeat(
        project.id,
        user,
        display_name,
        input.active_path,
        input.line,
    );
    let revisions = revisions(&cloud, user, project.id).await?;
    Ok(Json(TexPresenceResponse {
        collaborators,
        revisions,
    }))
}

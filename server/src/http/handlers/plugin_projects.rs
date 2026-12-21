use acloud_api::{CreateTexProjectResponse, PluginProjectTemplate, ResourceAccess};
use acloud_core::iam::catalogue::OFFICE_EDIT;
use acloud_core::{Cloud, Error};
use acloud_plugins::{LoadedPlugin, PluginManager};
use axum::Extension;
use laravel::prelude::*;

use super::tex_project_tree::{create, ensure_folders, resource};
use super::tex_projects::NewProject;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params((plugin, editor)): Params<(String, String)>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<NewProject>,
) -> Result<Json<CreateTexProjectResponse>> {
    let name = input.name.trim();
    if name.is_empty() || name.contains(['/', '\\']) || matches!(name, "." | "..") {
        return Err(Failure::invalid("name", "name_invalid"));
    }
    let contribution = manager
        .active_editors(&zone.snapshot, &zone.trust)
        .into_iter()
        .find(|e| {
            e.plugin_id == plugin && e.id == editor && matches!(e.access, ResourceAccess::Available)
        })
        .ok_or(Error::NotFound)?;
    let template = contribution
        .templates
        .iter()
        .find(|t| t.id == input.template)
        .ok_or_else(|| Failure::invalid("template", "unknown_template"))?;
    let loaded = manager
        .load_or_get(&plugin)
        .await
        .map_err(|_| Error::NotFound)?;
    if loaded.record.version != contribution.plugin_version
        || !loaded.record.enabled
        || !cloud
            .plugins
            .list_grants(&plugin)
            .await?
            .iter()
            .any(|g| g.scope == "files:write")
    {
        return Err(laravel::abort(403).into());
    }
    let user = account.user.id;
    let root = cloud.files.root(user).await?;
    let folder = ensure_folders(&cloud, user, root.node.id, &[&template.folder]).await?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(folder))
        .await?;
    let project = cloud.files.create_dir(user, folder, name).await?;
    let source = TemplateSource {
        loaded: &loaded,
        editor: &editor,
        spec: template,
        name,
    };
    match source.populate(&cloud, user, project.node.id).await {
        Ok(main_id) => Ok(Json(CreateTexProjectResponse { main_id })),
        Err(error) => {
            cloud.files.trash(user, project.node.id).await?;
            Err(error)
        }
    }
}

struct TemplateSource<'a> {
    loaded: &'a LoadedPlugin,
    editor: &'a str,
    spec: &'a PluginProjectTemplate,
    name: &'a str,
}

impl TemplateSource<'_> {
    async fn populate(&self, cloud: &Cloud, user: i64, root: i64) -> Result<i64> {
        let prefix = format!("assets/templates/{}/{}/", self.editor, self.spec.id);
        let mut main = None;
        for (file, bytes) in &self.loaded.files {
            let Some(path) = file.strip_prefix(&prefix) else {
                continue;
            };
            let parts: Vec<_> = path.split('/').collect();
            let (filename, folders) = parts.split_last().ok_or(Error::NotFound)?;
            let parent = ensure_folders(cloud, user, root, folders).await?;
            let text = std::str::from_utf8(bytes)
                .map_err(|_| Failure::invalid("template", "invalid_text"))?
                .replace(
                    "{{title:latex}}",
                    &super::tex_templates::escape_tex(self.name),
                );
            if text.len() > 1_048_576 {
                return Err(Failure::invalid("template", "project_too_large"));
            }
            let entry = create(cloud, user, parent, filename, text.as_bytes()).await?;
            if path == self.spec.main {
                main = Some(entry.node.id);
            }
        }
        Ok(main.ok_or(Error::NotFound)?)
    }
}

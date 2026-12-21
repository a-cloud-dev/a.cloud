use std::collections::HashSet;
use std::path::PathBuf;

use acloud_api::{TexCompileRequest, TexCompileResponse};
use acloud_core::iam::catalogue::OFFICE_VIEW;
use acloud_core::{Cloud, Error};
use acloud_plugins::PluginManager;
use axum::Extension;
use laravel::prelude::*;

use super::tex_project_tree::{project_of, resolve_file, resource, segments};
use super::tex_projects::require_plugin;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct CompileInput {
    #[validate(required.message("required"))]
    engine: String,
    #[validate(required.message("required"))]
    main_file: String,
    files: Vec<CompileFileInput>,
}

#[laravel::input]
pub struct CompileFileInput {
    #[validate(required.message("required"))]
    path: String,
    #[serde(default)]
    text: Option<String>,
}

pub(super) fn socket() -> Option<PathBuf> {
    std::env::var_os("TEX_COMPILER_SOCKET")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub(super) async fn available(cloud: &Cloud) -> Result<bool> {
    let Some(socket) = socket() else {
        return Ok(false);
    };
    if !enabled(cloud).await? {
        return Ok(false);
    }
    Ok(acloud_tex_compiler::available(&socket).await)
}

pub(super) async fn enabled(cloud: &Cloud) -> Result<bool> {
    let Some(plugin) = cloud.plugins.get_plugin("tex").await? else {
        return Ok(false);
    };
    let manifest: acloud_plugins::PluginManifest = serde_json::from_value(plugin.manifest_json)
        .map_err(|error| Failure::invalid("manifest", error.to_string()))?;
    if !manifest
        .config
        .instance
        .get("server_tex_enabled")
        .is_some_and(|field| field.field_type == "boolean")
    {
        return Ok(false);
    }
    let configs = cloud.plugins.list_configs("tex", "instance", "").await?;
    Ok(configs
        .iter()
        .any(|entry| entry.key == "server_tex_enabled" && entry.value_ciphertext == "true"))
}

fn main_document(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".tex") || lower.ends_with(".ltx")
}

async fn authorize_project(cloud: &Cloud, user: i64, id: i64, input: &CompileInput) -> Result<()> {
    let entry = cloud.files.find(user, id).await?;
    cloud.iam.require(user, OFFICE_VIEW, resource(id)).await?;
    if input.files.is_empty() || input.files.len() > 128 {
        return Err(Failure::invalid("files", "project_too_large"));
    }
    let mut paths = HashSet::new();
    let mut total = 0usize;
    for file in &input.files {
        total = total.saturating_add(file.text.as_deref().unwrap_or_default().len());
        if segments(&file.path).is_none() || !paths.insert(file.path.as_str()) {
            return Err(Failure::invalid("files", "invalid_path"));
        }
        if file.text.as_deref().unwrap_or_default().len() > 1_048_576 || total > 8_388_608 {
            return Err(Failure::invalid("files", "project_too_large"));
        }
    }
    if !paths.contains(input.main_file.as_str()) || !main_document(&input.main_file) {
        return Err(Failure::invalid("mainFile", "invalid_path"));
    }
    match project_of(cloud, user, &entry).await? {
        Some(project) => {
            for path in &paths {
                let parts =
                    segments(path).ok_or_else(|| Failure::invalid("files", "invalid_path"))?;
                let file = resolve_file(cloud, user, project.id, &parts).await?;
                cloud
                    .iam
                    .require(user, OFFICE_VIEW, resource(file.node.id))
                    .await?;
            }
        }
        None => {
            if paths.len() != 1 || input.main_file != "main.tex" || !main_document(&entry.node.name)
            {
                return Err(Failure::invalid("files", "invalid_path"));
            }
        }
    }
    Ok(())
}

pub async fn compile(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    Valid(input): Valid<CompileInput>,
) -> Result<Json<TexCompileResponse>> {
    require_plugin(&manager, &zone, false)?;
    let user = account.user.id;
    authorize_project(&cloud, user, id, &input).await?;
    if !enabled(&cloud).await? {
        return Err(laravel::abort(503).into());
    }
    let socket = socket().ok_or_else(|| Failure::from(laravel::abort(503)))?;
    let request = TexCompileRequest {
        engine: match input.engine.as_str() {
            "pdflatex" => acloud_api::TexEngine::Pdflatex,
            "xelatex" => acloud_api::TexEngine::Xelatex,
            "lualatex" => acloud_api::TexEngine::Lualatex,
            _ => return Err(Failure::invalid("engine", "invalid_engine")),
        },
        main_file: input.main_file,
        files: input
            .files
            .into_iter()
            .map(|file| acloud_api::TexCompileFile {
                path: file.path,
                text: file.text.unwrap_or_default(),
            })
            .collect(),
    };
    let request = serde_json::to_value(request)
        .map_err(std::io::Error::other)
        .map_err(Error::from)?;
    let response = acloud_tex_compiler::submit(&socket, format!("{user}:{id}"), request)
        .await
        .map_err(Error::from)?;
    let response = serde_json::from_value(response)
        .map_err(std::io::Error::other)
        .map_err(Error::from)?;
    Ok(Json(response))
}

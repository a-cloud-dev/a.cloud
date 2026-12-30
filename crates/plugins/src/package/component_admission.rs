use std::collections::{BTreeMap, BTreeSet};

use crate::error::{PluginError, Result};
use crate::manifest::{LiveSection, PluginManifest, ResourceSection};

mod apps;
mod assets;
mod begins;
mod component_sections;
mod files;
mod openers;
mod page;
mod provided_sections;
mod serves;
mod tools;

pub use assets::asset_media_type;
pub use component_sections::KEPT_PORTS;
pub(super) use files::is_folder;
pub use page::{NavEntry, PackagePage, PageManifest, Side, SurfaceSpec};
pub use provided_sections::is_field_interface;
pub use tools::{TOOLS_SCOPE, check_tool_input};

use super::{checked_sha256, extract_files, manifest_text, sanitize_entry_path, verify_signature};

#[derive(Debug)]
pub struct ComponentAdmission {
    manifest: PluginManifest,
    sha256: String,
    component: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
    package_files: Vec<(String, Vec<u8>)>,
    migrations: Vec<PackageMigration>,
    page: Option<PackagePage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageMigration {
    pub number: i64,
    pub name: String,
    pub statements: String,
}

const MIGRATIONS: &str = "migrations/";
const MAX_MIGRATION_NAME: usize = 100;

impl ComponentAdmission {
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    pub fn component(&self) -> &[u8] {
        &self.component
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    pub fn take_package_files(&mut self) -> Vec<(String, Vec<u8>)> {
        std::mem::take(&mut self.package_files)
    }

    pub fn migrations(&self) -> &[PackageMigration] {
        &self.migrations
    }

    pub fn page(&self) -> Option<&PackagePage> {
        self.page.as_ref()
    }
}

pub fn verify_component_package(
    bytes: &[u8],
    expected_sha256: &str,
    trusted_public_key: &str,
    signature: &str,
) -> Result<ComponentAdmission> {
    let sha256 = checked_sha256(bytes, Some(expected_sha256))?;
    verify_signature(bytes, trusted_public_key, signature)?;
    let mut files = extract_files(bytes)?;
    let mut manifest = PluginManifest::parse_component_toml(manifest_text(&files)?)?;
    if sanitize_entry_path(&manifest.entry)? != manifest.entry || manifest.entry == "manifest.toml"
    {
        return Err(PluginError::InvalidManifest(
            "component entry must be an unambiguous archive path".to_owned(),
        ));
    }
    let component = files.remove(&manifest.entry).ok_or_else(|| {
        PluginError::InvalidPackage(format!("missing component entry `{}`", manifest.entry))
    })?;
    if !wasmparser::Parser::is_component(&component) {
        return Err(PluginError::InvalidPackage(
            "entry is not a WebAssembly component".to_owned(),
        ));
    }
    wasmparser::Validator::new()
        .validate_all(&component)
        .map_err(|error| PluginError::InvalidPackage(format!("invalid component: {error}")))?;
    let package_files = files::take(&manifest, &mut files)?;
    let migrations = migrations(&files)?;
    require_reachable_floor(&manifest, &migrations)?;
    require_sound_resources(&manifest.resources)?;
    component_sections::require_sound(&manifest)?;
    serves::require_sound(&manifest)?;
    let page = page::page(&files)?;
    require_surface_scope(&manifest, page.as_ref())?;
    tools::admit(&mut manifest, &files)?;
    openers::require_sound(&manifest, page.as_ref(), &files)?;
    begins::require_sound(&manifest, page.is_some())?;
    apps::require_sound(&manifest, page.as_ref())?;
    Ok(ComponentAdmission {
        manifest,
        sha256,
        component,
        files,
        package_files,
        migrations,
        page,
    })
}

const SURFACE: &str = "acloud:surface";

fn require_surface_scope(manifest: &PluginManifest, page: Option<&PackagePage>) -> Result<()> {
    let draws = page.is_some_and(|page| !page.manifest.surfaces.is_empty());
    let is_listed = manifest
        .capabilities
        .scopes
        .iter()
        .any(|scope| scope == SURFACE);
    if draws && !is_listed {
        return Err(PluginError::InvalidManifest(
            "a page with surfaces lists acloud:surface in capabilities.scopes".to_owned(),
        ));
    }
    Ok(())
}

fn misnamed(path: &str) -> PluginError {
    PluginError::InvalidPackage(format!(
        "`{path}` is not named migrations/<number>_<name>.sql"
    ))
}

fn migration(path: &str, rest: &str, content: Vec<u8>) -> Result<PackageMigration> {
    let (number, name) = rest
        .strip_suffix(".sql")
        .and_then(|stem| stem.split_once('_'))
        .ok_or_else(|| misnamed(path))?;
    let is_digits = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    let is_name = (1..=MAX_MIGRATION_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    let number = number.parse::<i64>().ok().filter(|number| *number > 0);
    let (Some(number), true, true) = (number, is_digits, is_name) else {
        return Err(misnamed(path));
    };
    let statements = String::from_utf8(content)
        .map_err(|_| PluginError::InvalidPackage(format!("`{path}` is not UTF-8")))?;
    Ok(PackageMigration {
        number,
        name: name.to_owned(),
        statements,
    })
}

fn migrations(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<PackageMigration>> {
    let mut found = files
        .iter()
        .filter_map(|(path, content)| {
            let rest = path.strip_prefix(MIGRATIONS)?;
            Some(migration(path, rest, content.clone()))
        })
        .collect::<Result<Vec<_>>>()?;
    found.sort_by_key(|migration| migration.number);
    if found.windows(2).any(|two| two[0].number == two[1].number) {
        return Err(PluginError::InvalidPackage(
            "two migrations have the same number".to_owned(),
        ));
    }
    Ok(found)
}

const MAX_KINDS: usize = 16;
const MAX_ACTIONS: usize = 16;

fn is_name(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn is_sound(resource: &ResourceSection) -> bool {
    let declares = |action: &String| resource.actions.contains(action);
    is_name(&resource.kind)
        && (1..=MAX_ACTIONS).contains(&resource.actions.len())
        && resource.actions.iter().all(|action| is_name(action))
        && resource.to_see.iter().all(declares)
        && resource.roles.len() <= MAX_ACTIONS
        && resource
            .roles
            .iter()
            .all(|(name, actions)| is_name(name) && actions.iter().all(declares))
        && resource.live.iter().all(|live| match live {
            LiveSection::Shares { read, write } => declares(read) && declares(write),
            LiveSection::Word(_) => resource.actions.iter().any(|action| action == "share"),
        })
}

fn require_seeing(resources: &[ResourceSection]) -> Result<()> {
    let blind = resources.iter().find(|resource| {
        resource.to_see.is_none() && !resource.actions.iter().any(|action| action == "view")
    });
    match blind {
        None => Ok(()),
        Some(resource) => Err(PluginError::InvalidManifest(format!(
            "resource `{}` has no action \"view\": write to_see = \"<action>\" with the action a person needs to see it",
            resource.kind
        ))),
    }
}

fn require_sound_resources(resources: &[ResourceSection]) -> Result<()> {
    let kinds: BTreeSet<&str> = resources.iter().map(|r| r.kind.as_str()).collect();
    if resources.len() <= MAX_KINDS
        && kinds.len() == resources.len()
        && resources.iter().all(is_sound)
    {
        return require_seeing(resources);
    }
    Err(PluginError::InvalidManifest(
        "resources need unique kinds, 1 to 16 actions of a-z 0-9 . _ -, to_see, roles and live access of declared actions or \"guarded\" beside \"share\""
            .to_owned(),
    ))
}

fn require_reachable_floor(
    manifest: &PluginManifest,
    migrations: &[PackageMigration],
) -> Result<()> {
    let newest = migrations.last().map_or(0, |migration| migration.number);
    match manifest.database.compatible_from {
        Some(floor) if !(0..=newest).contains(&floor) => Err(PluginError::InvalidManifest(
            format!("database.compatible_from must be between 0 and {newest}"),
        )),
        _ => Ok(()),
    }
}

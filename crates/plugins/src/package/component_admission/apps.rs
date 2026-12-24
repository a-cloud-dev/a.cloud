use std::collections::BTreeSet;

use crate::AppSection;
use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;

use super::page::{ICONS, PackagePage, is_name};

const MAX_APPS: usize = 8;
const MAX_NAME: usize = 60;
const MAX_PATH: usize = 200;

pub(super) fn require_sound(manifest: &PluginManifest, page: Option<&PackagePage>) -> Result<()> {
    let apps = &manifest.apps;
    if apps.is_empty() {
        return Ok(());
    }
    if page.is_none() {
        return Err(refused("needs a page"));
    }
    let ids: BTreeSet<&str> = apps.iter().map(|app| app.id.as_str()).collect();
    let paths: BTreeSet<&str> = apps.iter().map(|app| app.path.as_str()).collect();
    let are_distinct = ids.len() == apps.len() && paths.len() == apps.len();
    if apps.len() <= MAX_APPS && are_distinct && apps.iter().all(is_app) {
        return Ok(());
    }
    Err(refused(
        "at most 8 [[apps]], each with its own id and path inside the plugin, \
         names with `en` and a known icon",
    ))
}

fn is_app(app: &AppSection) -> bool {
    let is_shown = |name: &String| (1..=MAX_NAME).contains(&name.chars().count());
    is_name(&app.id)
        && app.names.contains_key("en")
        && app.names.values().all(is_shown)
        && ICONS.contains(&app.icon.as_str())
        && is_path(&app.path)
}

fn is_path(path: &str) -> bool {
    path.len() <= MAX_PATH
        && path.starts_with('/')
        && !path.contains("//")
        && !path.contains("..")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/_-".contains(&byte))
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidManifest(format!("apps of a plugin: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> AppSection {
        AppSection {
            id: "docs".to_owned(),
            names: [("en".to_owned(), "Documents".to_owned())].into(),
            icon: "note".to_owned(),
            path: "/docs".to_owned(),
        }
    }

    #[test]
    fn an_app_has_an_english_name_a_known_icon_and_a_path_inside_the_plugin() {
        assert!(is_app(&app()));
        let mut unnamed = app();
        unnamed.names.clear();
        let mut broken = vec![unnamed];
        for (id, icon, path) in [
            ("Docs", "note", "/docs"),
            ("../admin", "note", "/docs"),
            ("docs", "crown", "/docs"),
            ("docs", "note", "docs"),
            ("docs", "note", "//other.example"),
            ("docs", "note", "/../admin"),
            ("docs", "note", "/%2e%2e/admin"),
            ("docs", "note", "/docs?next=1"),
            ("docs", "note", "/a b"),
        ] {
            broken.push(AppSection {
                id: id.to_owned(),
                icon: icon.to_owned(),
                path: path.to_owned(),
                ..app()
            });
        }
        for one in broken {
            assert!(!is_app(&one), "{one:?}");
        }
    }
}

use acloud_api::PluginApp;
use acloud_core::plugins::{ComponentPageRef, LivePage};
use acloud_plugins::package::PageManifest;
use serde::Serialize;

use crate::http::{Failure, Result};

const ENCODED: [&str; 5] = ["%2e", "%2f", "%5c", "%25", "%00"];

#[derive(Debug, Default)]
pub struct ShownPage {
    pub name: String,
    pub props: String,
    pub file_count: usize,
}

#[derive(Debug)]
pub enum PageAnswer {
    Page(ShownPage),
    Redirect(String),
    Data(String),
    Done,
    Invalid(Vec<(String, String)>),
    NotFound,
    Denied,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Visit,
    Call,
}

#[derive(Serialize)]
pub struct PluginRef {
    pub id: String,
    #[serde(flatten)]
    manifest: PageManifest,
    digest: String,
    bundle: String,
}

impl PluginRef {
    pub fn new(id: &str, page: ComponentPageRef) -> Result<Self> {
        let manifest = serde_json::from_value(page.manifest)
            .map_err(|error| Failure::from(laravel::Error::new(500, error)))?;
        Ok(Self {
            id: id.to_owned(),
            manifest,
            bundle: format!("/apps/{id}/bundle/{}.js", page.bundle_digest),
            digest: page.bundle_digest,
        })
    }
}

pub fn app(page: LivePage) -> Option<PluginApp> {
    let manifest: PageManifest = serde_json::from_value(page.manifest).ok()?;
    Some(PluginApp {
        href: format!("/apps/{}", page.plugin),
        id: page.plugin,
        name: manifest.name,
        icon: Some(manifest.icon).filter(|icon| !icon.is_empty()),
    })
}

pub fn address(plugin: &str, path: &str) -> Option<String> {
    let is_unsafe = |c: char| c.is_whitespace() || c.is_control() || c == '\\';
    if !path.starts_with('/') || path.starts_with("//") || path.chars().any(is_unsafe) {
        return None;
    }
    let route = path.split(['?', '#']).next().unwrap_or_default();
    let lower = route.to_ascii_lowercase();
    let climbs = route.split('/').any(|part| part == "." || part == "..");
    if climbs || ENCODED.iter().any(|code| lower.contains(code)) {
        return None;
    }
    let rest = path.strip_prefix('/').unwrap_or(path);
    if rest.is_empty() || rest.starts_with(['?', '#']) {
        return Some(format!("/apps/{plugin}{rest}"));
    }
    Some(format!("/apps/{plugin}/{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_stays_inside_the_plugin() {
        assert_eq!(address("notes", "/").as_deref(), Some("/apps/notes"));
        assert_eq!(
            address("notes", "/?page=2").as_deref(),
            Some("/apps/notes?page=2")
        );
        assert_eq!(address("notes", "/3").as_deref(), Some("/apps/notes/3"));
    }

    #[test]
    fn an_address_that_leaves_the_plugin_is_refused() {
        for path in [
            "",
            "3",
            "//other.example",
            "/..",
            "/../admin",
            "/a/./b",
            "/%2e%2e/admin",
            "/a%2Fb",
            "/a\\b",
            "/a b",
            "/a\nb",
        ] {
            assert_eq!(address("notes", path), None, "{path}");
        }
    }
}

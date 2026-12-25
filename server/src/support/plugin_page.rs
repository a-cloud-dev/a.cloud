use acloud_api::{AppEntry, InstalledApp};
use acloud_core::plugins::{ComponentPageRef, LivePage};
use acloud_plugins::AppSection;
use acloud_plugins::package::PageManifest;
use serde::Serialize;

use crate::http::{Failure, Result};

const ENCODED: [&str; 5] = ["%2e", "%2f", "%5c", "%25", "%00"];

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Watched {
    pub about: acloud_core::capabilities::LiveSubject,
    pub only: Vec<String>,
}

#[derive(Debug, Default)]
pub struct ShownPage {
    pub name: String,
    pub props: String,
    pub files: Vec<ShownFile>,
    pub watch: Vec<Watched>,
}

#[derive(Debug)]
pub struct ShownFile {
    pub key: String,
    pub source: Source,
    pub presentation: Presentation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Blob(String),
    File(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Inline,
    Thumbnail,
    Download,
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
    logo: Option<String>,
    assets: Option<String>,
}

pub fn logo_address(plugin: &str, sha256: &str) -> String {
    format!("/apps/{plugin}/logo/{sha256}")
}

impl PluginRef {
    pub fn new(
        id: &str,
        page: ComponentPageRef,
        logo: Option<String>,
        language: &str,
    ) -> Result<Self> {
        let manifest = serde_json::from_value::<PageManifest>(page.manifest)
            .map_err(|error| Failure::from(laravel::Error::new(500, error)))?
            .in_language(language);
        Ok(Self {
            id: id.to_owned(),
            manifest,
            bundle: format!("/apps/{id}/bundle/{}.js", page.bundle_digest),
            digest: page.bundle_digest,
            logo,
            assets: page.assets_digest,
        })
    }
}

pub fn edition(page: &ComponentPageRef) -> String {
    let assets = page.assets_digest.as_deref().unwrap_or_default();
    format!("{}.{assets}", page.bundle_digest)
}

pub fn language(cookies: Option<&str>, accepted: Option<&str>) -> &'static str {
    let chosen = cookies
        .into_iter()
        .flat_map(|all| all.split(';'))
        .find_map(|one| {
            let pair = one.trim();
            pair.strip_prefix("__Host-")
                .unwrap_or(pair)
                .strip_prefix("acloud.locale=")
                .filter(|value| matches!(*value, "en" | "de"))
        });
    let preferred = chosen.or(accepted).unwrap_or_default();
    if preferred.to_ascii_lowercase().starts_with("de") {
        "de"
    } else {
        "en"
    }
}

pub fn app(page: LivePage, language: &str) -> Option<InstalledApp> {
    let manifest = serde_json::from_value::<PageManifest>(page.manifest)
        .ok()?
        .in_language(language);
    let logo = page
        .logo_digest
        .map(|digest| logo_address(&page.plugin, &digest));
    let apps = entries(&page.plugin, page.apps, language);
    Some(InstalledApp {
        id: page.plugin,
        name: manifest.name.into(),
        logo,
        apps,
    })
}

fn entries(plugin: &str, sections: serde_json::Value, language: &str) -> Vec<AppEntry> {
    let sections = match serde_json::from_value::<Vec<AppSection>>(sections) {
        Ok(sections) => sections,
        Err(error) => {
            tracing::error!(%error, plugin, "the apps of a plugin cannot be read");
            return Vec::new();
        }
    };
    sections
        .into_iter()
        .filter_map(|section| {
            let mut names = section.names;
            let name = names.remove(language).or_else(|| names.remove("en"))?;
            Some(AppEntry {
                href: address(plugin, &section.path)?,
                id: section.id,
                name,
                icon: section.icon,
            })
        })
        .collect()
}

pub fn app_at<'a>(apps: &'a [AppEntry], href: &str) -> Option<&'a AppEntry> {
    let route = href.split(['?', '#']).next().unwrap_or_default();
    apps.iter()
        .filter(|app| {
            route
                .strip_prefix(&app.href)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .max_by_key(|app| app.href.len())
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
    fn the_language_is_the_chosen_one_and_else_the_one_of_the_browser() {
        for (cookies, accepted, expected) in [
            (Some("a=1; acloud.locale=de"), Some("en-US"), "de"),
            (Some("acloud.locale=en"), Some("de-DE"), "en"),
            (Some("acloud.locale=fr"), Some("de-CH,de;q=0.9"), "de"),
            (None, None, "en"),
        ] {
            assert_eq!(language(cookies, accepted), expected);
        }
    }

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
    fn the_apps_of_a_plugin_are_named_in_the_language_and_found_by_their_path() {
        let sections = serde_json::json!([
            {"id": "all", "names": {"en": "Office"}, "icon": "app", "path": "/"},
            {"id": "docs", "names": {"en": "Documents", "de": "Dokumente"}, "icon": "note", "path": "/docs"},
        ]);
        let apps = entries("office", sections, "de");

        let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Office", "Dokumente"]);
        for (path, expected) in [
            ("/docs/7", "docs"),
            ("/docs?open=7", "docs"),
            ("/docsx", "all"),
            ("/", "all"),
        ] {
            let href = address("office", path).unwrap_or_default();
            let found = app_at(&apps, &href).map(|app| app.id.as_str());
            assert_eq!(found, Some(expected), "{path}");
        }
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

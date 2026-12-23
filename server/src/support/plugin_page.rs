use acloud_api::InstalledApp;
use acloud_core::plugins::{ComponentPageRef, LivePage};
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

pub fn language(cookies: Option<&str>, accepted: Option<&str>) -> &'static str {
    let chosen = cookies
        .into_iter()
        .flat_map(|all| all.split(';'))
        .find_map(|one| {
            one.trim()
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
    Some(InstalledApp {
        id: page.plugin,
        name: manifest.name.into(),
        logo,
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

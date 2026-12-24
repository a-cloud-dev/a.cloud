use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};

use super::assets::assets;

const BUNDLE: &str = "page/page.js";
const MANIFEST: &str = "page/page.json";
const MAX_BUNDLE_BYTES: usize = 4 * 1024 * 1024;
const MAX_NAV: usize = 20;
const MAX_SURFACES: usize = 8;
const MAX_NAME: usize = 32;
const MAX_LABEL: usize = 60;
const MAX_PATH: usize = 2000;
pub(super) const ICONS: [&str; 12] = [
    "app", "note", "board", "list", "check", "inbox", "calendar", "people", "folder", "chart",
    "tag", "settings",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Label {
    One(String),
    Translated(Translated),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translated {
    pub en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<String>,
}

impl Label {
    fn texts(&self) -> [Option<&str>; 2] {
        match self {
            Self::One(text) => [Some(text), None],
            Self::Translated(found) => [Some(&found.en), found.de.as_deref()],
        }
    }

    fn in_language(&self, language: &str) -> Self {
        let [first, german] = self.texts();
        let chosen = german.filter(|_| language == "de").or(first);
        Self::One(chosen.unwrap_or_default().to_owned())
    }
}

impl From<Label> for String {
    fn from(label: Label) -> Self {
        label.texts()[0].unwrap_or_default().to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavEntry {
    pub label: Label,
    pub icon: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Strip,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageManifest {
    pub name: Label,
    pub icon: String,
    pub nav: Vec<NavEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub surfaces: BTreeMap<String, SurfaceSpec>,
}

impl PageManifest {
    #[must_use]
    pub fn in_language(mut self, language: &str) -> Self {
        self.name = self.name.in_language(language);
        for entry in &mut self.nav {
            entry.label = entry.label.in_language(language);
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceSpec {
    pub script: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackagePage {
    pub manifest: PageManifest,
    pub bundle: Vec<u8>,
    pub assets: Vec<String>,
}

pub(super) fn page(files: &BTreeMap<String, Vec<u8>>) -> Result<Option<PackagePage>> {
    match (files.get(MANIFEST), files.get(BUNDLE)) {
        (None, None) => Ok(None),
        (Some(manifest), Some(bundle)) if bundle.len() <= MAX_BUNDLE_BYTES => {
            let manifest: PageManifest = serde_json::from_slice(manifest)
                .map_err(|error| refused(&format!("{MANIFEST}: {error}")))?;
            require_sound(&manifest)?;
            let assets = assets(files)?;
            require_scripts(&manifest, &assets)?;
            Ok(Some(PackagePage {
                manifest,
                bundle: bundle.clone(),
                assets,
            }))
        }
        (Some(_), Some(_)) => Err(refused("the page is larger than 4 MiB")),
        _ => Err(refused("a page needs both page/page.js and page/page.json")),
    }
}

fn require_sound(manifest: &PageManifest) -> Result<()> {
    let is_label = |label: &Label| {
        label
            .texts()
            .iter()
            .flatten()
            .all(|text| (1..=MAX_LABEL).contains(&text.chars().count()))
    };
    let is_icon = |name: &str| ICONS.contains(&name);
    let is_entry = |entry: &NavEntry| {
        is_label(&entry.label)
            && is_icon(&entry.icon)
            && entry.path.starts_with('/')
            && entry.path.len() <= MAX_PATH
    };
    if is_label(&manifest.name)
        && is_icon(&manifest.icon)
        && manifest.nav.len() <= MAX_NAV
        && manifest.nav.iter().all(is_entry)
    {
        return Ok(());
    }
    Err(refused(
        "page/page.json needs a name, a known icon and at most 20 entries inside the plugin",
    ))
}

pub(super) fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn require_scripts(manifest: &PageManifest, assets: &[String]) -> Result<()> {
    let is_script = |script: &str| {
        (script.ends_with(".js") || script.ends_with(".mjs"))
            && assets.iter().any(|path| path == script)
    };
    let is_surface =
        |(name, surface): (&String, &SurfaceSpec)| is_name(name) && is_script(&surface.script);
    if manifest.surfaces.len() <= MAX_SURFACES && manifest.surfaces.iter().all(is_surface) {
        return Ok(());
    }
    Err(refused(
        "page/page.json names at most 8 surfaces, each with a script in assets/",
    ))
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidPackage(reason.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(manifest: &str) -> BTreeMap<String, Vec<u8>> {
        BTreeMap::from([
            (MANIFEST.to_owned(), manifest.as_bytes().to_vec()),
            (BUNDLE.to_owned(), b"code".to_vec()),
        ])
    }

    #[test]
    fn a_package_may_have_no_page_but_never_half_of_one() {
        assert_eq!(page(&BTreeMap::new()).ok(), Some(None));
        let mut half = files("{}");
        half.remove(MANIFEST);
        assert!(page(&half).is_err());
    }

    #[test]
    fn names_may_be_told_in_two_languages_with_english_required() {
        let two = r#"{"name":{"en":"Work","de":"Arbeit"},"icon":"note","nav":[{"label":{"en":"All"},"icon":"list","path":"/"}]}"#;
        let shown = page(&files(two))
            .ok()
            .flatten()
            .map(|found| found.manifest.in_language("de"));
        let names = shown.map(|manifest| {
            (
                String::from(manifest.name),
                manifest
                    .nav
                    .into_iter()
                    .map(|entry| entry.label.into())
                    .collect::<Vec<String>>(),
            )
        });
        assert_eq!(names, Some(("Arbeit".to_owned(), vec!["All".to_owned()])));
        for broken in [
            two.replace(r#""en":"Work","#, ""),
            two.replace("\"Arbeit\"", "\"\""),
            two.replace(r#""de":"Arbeit""#, r#""fr":"Travail""#),
        ] {
            assert!(page(&files(&broken)).is_err(), "{broken}");
        }
    }

    #[test]
    fn a_surface_needs_its_script_in_the_assets() {
        let declared =
            r#"{"name":"Draw","icon":"app","nav":[],"surfaces":{"editor":{"script":"editor.js"}}}"#;
        let mut package = files(declared);
        assert!(page(&package).is_err());
        package.insert("assets/editor.js".to_owned(), b"export default 1".to_vec());
        let found = page(&package).ok().flatten().map(|found| found.assets);
        assert_eq!(found.map(|assets| assets.len()), Some(1));
        package.insert("assets/notes.exe".to_owned(), b"x".to_vec());
        assert!(page(&package).is_err());
    }

    #[test]
    fn navigation_stays_inside_the_plugin_and_icons_are_known() {
        let sound =
            r#"{"name":"Notes","icon":"note","nav":[{"label":"All","icon":"list","path":"/"}]}"#;
        assert!(page(&files(sound)).is_ok());
        for broken in [
            sound.replace("\"/\"", "\"https://elsewhere.example\""),
            sound.replace("\"note\"", "\"skull\""),
            sound.replace("\"Notes\"", "\"\""),
            sound.replace("\"nav\"", "\"extra\":1,\"nav\""),
        ] {
            assert!(page(&files(&broken)).is_err(), "{broken}");
        }
    }
}

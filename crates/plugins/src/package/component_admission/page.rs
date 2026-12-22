use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};

const BUNDLE: &str = "page/page.js";
const MANIFEST: &str = "page/page.json";
const MAX_BUNDLE_BYTES: usize = 4 * 1024 * 1024;
const MAX_NAV: usize = 20;
const MAX_LABEL: usize = 60;
const MAX_PATH: usize = 2000;
const ICONS: [&str; 12] = [
    "app", "note", "board", "list", "check", "inbox", "calendar", "people", "folder", "chart",
    "tag", "settings",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavEntry {
    pub label: String,
    pub icon: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageManifest {
    pub name: String,
    pub icon: String,
    pub nav: Vec<NavEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackagePage {
    pub manifest: PageManifest,
    pub bundle: Vec<u8>,
}

pub(super) fn page(files: &BTreeMap<String, Vec<u8>>) -> Result<Option<PackagePage>> {
    match (files.get(MANIFEST), files.get(BUNDLE)) {
        (None, None) => Ok(None),
        (Some(manifest), Some(bundle)) if bundle.len() <= MAX_BUNDLE_BYTES => {
            let manifest: PageManifest = serde_json::from_slice(manifest)
                .map_err(|error| refused(&format!("{MANIFEST}: {error}")))?;
            require_sound(&manifest)?;
            Ok(Some(PackagePage {
                manifest,
                bundle: bundle.clone(),
            }))
        }
        (Some(_), Some(_)) => Err(refused("the page is larger than 4 MiB")),
        _ => Err(refused("a page needs both page/page.js and page/page.json")),
    }
}

fn require_sound(manifest: &PageManifest) -> Result<()> {
    let is_label = |text: &str| (1..=MAX_LABEL).contains(&text.chars().count());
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

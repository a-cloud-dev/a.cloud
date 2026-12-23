use std::collections::BTreeMap;

use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;
use crate::{CreatesSection, OpensSection};

use super::assets::DIRECTORY;
use super::page::PackagePage;

const FILES: &str = "acloud:platform/files";
const PLACEHOLDER: &str = "{file}";
const MAX_SECTIONS: usize = 8;
const MAX_EXTENSIONS: usize = 32;
const MAX_EXTENSION: usize = 16;
const MAX_TYPE: usize = 100;
const MAX_PATH: usize = 200;
const MAX_NAME: usize = 60;
const MAX_TEMPLATE_BYTES: usize = 1024 * 1024;

pub(super) fn require_sound(
    manifest: &PluginManifest,
    page: Option<&PackagePage>,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let (opens, creates) = (&manifest.opens, &manifest.creates);
    if opens.is_empty() && creates.is_empty() {
        return Ok(());
    }
    let has_files = manifest.capabilities.scopes.iter().any(|one| one == FILES);
    if page.is_none() || !has_files {
        return Err(refused("needs a page and acloud:platform/files"));
    }
    if opens.len() > MAX_SECTIONS || !opens.iter().all(is_opener) {
        return Err(refused(
            "each [[opens]] names extensions and a path inside the app with {file}",
        ));
    }
    let is_creator = |one: &CreatesSection| is_creator(one, opens, page, files);
    if creates.len() > MAX_SECTIONS || !creates.iter().all(is_creator) {
        return Err(refused(
            "each [[creates]] names an extension the app opens, names with `en` \
             and a template in assets/ of at most 1 MiB",
        ));
    }
    Ok(())
}

fn is_extension(text: &str) -> bool {
    (1..=MAX_EXTENSION).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

fn is_type(text: &str) -> bool {
    text.len() <= MAX_TYPE
        && text.split('/').count() == 2
        && text.split('/').all(|part| !part.is_empty())
        && text.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"/+.-".contains(&byte)
        })
}

fn is_path(path: &str) -> bool {
    let rest = path.replacen(PLACEHOLDER, "0", 1);
    path.len() <= MAX_PATH
        && path.contains(PLACEHOLDER)
        && rest.starts_with('/')
        && !rest.contains("//")
        && !rest.contains("..")
        && rest
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/_-.?=&".contains(&byte))
}

fn is_opener(section: &OpensSection) -> bool {
    (1..=MAX_EXTENSIONS).contains(&section.extensions.len())
        && section.extensions.iter().all(|one| is_extension(one))
        && section.types.len() <= MAX_EXTENSIONS
        && section.types.iter().all(|one| is_type(one))
        && is_path(&section.path)
}

fn is_creator(
    section: &CreatesSection,
    opens: &[OpensSection],
    page: Option<&PackagePage>,
    files: &BTreeMap<String, Vec<u8>>,
) -> bool {
    let is_name = |name: &String| (1..=MAX_NAME).contains(&name.chars().count());
    let is_template = page.is_some_and(|page| page.assets.contains(&section.template))
        && files
            .get(&format!("{DIRECTORY}{}", section.template))
            .is_some_and(|bytes| bytes.len() <= MAX_TEMPLATE_BYTES);
    opens
        .iter()
        .any(|one| one.extensions.contains(&section.extension))
        && section.names.contains_key("en")
        && section.names.values().all(is_name)
        && is_template
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidManifest(format!("files an app opens: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_inside_the_app_and_names_the_file() {
        assert!(is_path("/open/{file}"));
        assert!(is_path("/?open={file}"));
        for path in [
            "/open",
            "open/{file}",
            "//other.example/{file}",
            "/../admin/{file}",
            "/a b/{file}",
            "/%2e%2e/{file}",
            "/{file}#x",
            "/{file}/{file}",
        ] {
            assert!(!is_path(path), "{path}");
        }
    }

    #[test]
    fn extensions_and_types_are_plain_lowercase_names() {
        assert!(is_extension("docx") && is_type("text/plain"));
        for extension in ["", ".docx", "DOCX", "a/b", "waytoolongextension"] {
            assert!(!is_extension(extension), "{extension}");
        }
        for kind in ["text", "text/", "a/b/c", "Text/Plain", "text/plain; q=1"] {
            assert!(!is_type(kind), "{kind}");
        }
    }
}

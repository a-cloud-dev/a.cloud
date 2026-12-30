use std::collections::BTreeMap;

use crate::error::{PluginError, Result};

pub(super) const DIRECTORY: &str = "assets/";
const MAX_PATH: usize = 200;

pub fn asset_media_type(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit_once('.')?;
    Some(match extension {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "docx" | "xlsx" | "pptx" | "pdf" | "bin" | "dat" => "application/octet-stream",
        _ => return None,
    })
}

fn is_segment(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

pub(super) fn is_plain_path(path: &str) -> bool {
    path.len() <= MAX_PATH && path.split('/').all(is_segment)
}

fn is_sound(path: &str) -> bool {
    is_plain_path(path) && asset_media_type(path).is_some()
}

pub(super) fn assets(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<String>> {
    files
        .keys()
        .filter_map(|path| path.strip_prefix(DIRECTORY))
        .map(|path| {
            if is_sound(path) {
                Ok(path.to_owned())
            } else {
                Err(PluginError::InvalidPackage(format!(
                    "`assets/{path}` has a name or a type that cannot be served"
                )))
            }
        })
        .collect()
}

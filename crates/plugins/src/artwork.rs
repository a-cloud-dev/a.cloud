use std::collections::BTreeMap;
use std::io::Cursor;

use image::{ImageFormat, ImageReader};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};

use crate::error::{PluginError, Result};
use crate::listing::{Listing, Screenshot};
use crate::package::{sanitize_entry_path, sha256_hex};

const KIB: u64 = 1024;
const MAX_SVG: u64 = 64 * KIB;
const MAX_ICON: u64 = 256 * KIB;
const MAX_SCREENSHOT: u64 = 1024 * KIB;
const MAX_VIDEO: u64 = 8 * 1024 * KIB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Icon,
    Screenshot,
    Video,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    pub path: String,
    pub sha256: String,
    pub size: u64,
    #[serde(rename = "type")]
    pub media_type: String,
}

pub fn declared(listing: &Listing) -> Vec<(Role, &str)> {
    let icon = listing.icon.as_deref().map(|path| (Role::Icon, path));
    let video = listing.video.as_deref().map(|path| (Role::Video, path));
    let screenshots = listing.screenshots.iter().map(Screenshot::file);
    icon.into_iter()
        .chain(screenshots.map(|path| (Role::Screenshot, path)))
        .chain(video)
        .collect()
}

pub fn from_files(listing: &Listing, files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<Artwork>> {
    declared(listing)
        .into_iter()
        .map(|(role, path)| {
            let bytes = files
                .get(path)
                .ok_or_else(|| refused(path, "is missing in the package"))?;
            describe(role, path, bytes)
        })
        .collect()
}

pub fn expected<'a>(listing: &Listing, entries: &'a [Artwork]) -> Result<Vec<(Role, &'a Artwork)>> {
    let wanted = declared(listing);
    if wanted.len() != entries.len() {
        return Err(refused("artwork", "does not match the listing"));
    }
    wanted
        .into_iter()
        .map(|(role, path)| {
            let entry = entries
                .iter()
                .find(|entry| entry.path == path)
                .ok_or_else(|| refused(path, "has no artwork entry"))?;
            if entry.media_type != media_type(path)? || entry.size > limit(role, &entry.media_type)?
            {
                return Err(refused(path, "has the wrong type or is too large"));
            }
            Ok((role, entry))
        })
        .collect()
}

pub fn verify(role: Role, entry: &Artwork, bytes: &[u8]) -> Result<()> {
    if describe(role, &entry.path, bytes)? == *entry {
        Ok(())
    } else {
        Err(refused(&entry.path, "differs from its index entry"))
    }
}

pub fn describe(role: Role, path: &str, bytes: &[u8]) -> Result<Artwork> {
    if sanitize_entry_path(path)? != path {
        return Err(refused(path, "is not a plain path"));
    }
    let media_type = media_type(path)?;
    let size = bytes.len() as u64;
    if size > limit(role, media_type)? {
        return Err(refused(path, "is too large"));
    }
    match media_type {
        "image/svg+xml" => check_svg(path, bytes)?,
        "video/mp4" if bytes.get(4..8) != Some(b"ftyp") => {
            return Err(refused(path, "is not an MP4 video"));
        }
        "video/mp4" => {}
        raster => check_raster(role, path, raster, bytes)?,
    }
    Ok(Artwork {
        path: path.to_owned(),
        sha256: sha256_hex(bytes),
        size,
        media_type: media_type.to_owned(),
    })
}

pub fn media_type(path: &str) -> Result<&'static str> {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("svg") => Ok("image/svg+xml"),
        Some("png") => Ok("image/png"),
        Some("webp") => Ok("image/webp"),
        Some("mp4") => Ok("video/mp4"),
        _ => Err(refused(path, "has an unsupported file type")),
    }
}

fn limit(role: Role, media_type: &str) -> Result<u64> {
    match (role, media_type) {
        (Role::Icon, "image/svg+xml") => Ok(MAX_SVG),
        (Role::Icon, "image/png" | "image/webp") => Ok(MAX_ICON),
        (Role::Screenshot, "image/png" | "image/webp") => Ok(MAX_SCREENSHOT),
        (Role::Video, "video/mp4") => Ok(MAX_VIDEO),
        _ => Err(refused(media_type, "is not allowed here")),
    }
}

fn check_raster(role: Role, path: &str, media_type: &str, bytes: &[u8]) -> Result<()> {
    let format = if media_type == "image/png" {
        ImageFormat::Png
    } else {
        ImageFormat::WebP
    };
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| refused(path, "is not a readable picture"))?;
    let fits = match role {
        Role::Icon => width == height && (128..=1024).contains(&width),
        _ => (640..=3840).contains(&width) && (360..=2400).contains(&height),
    };
    if fits {
        Ok(())
    } else {
        Err(refused(path, "has the wrong width or height"))
    }
}

fn check_svg(path: &str, bytes: &[u8]) -> Result<()> {
    let unsafe_file = || {
        refused(
            path,
            "must be a square SVG without scripts or outside files",
        )
    };
    let text = std::str::from_utf8(bytes).map_err(|_| unsafe_file())?;
    let lower = text.to_ascii_lowercase();
    let is_disguised = lower.contains('\\') || lower.contains("&#");
    let loads_outside = lower.matches("url(").count() != lower.matches("url(#").count();
    if is_disguised || loads_outside || lower.contains("@import") {
        return Err(unsafe_file());
    }
    let mut reader = Reader::from_str(text);
    let mut has_root = false;
    loop {
        match reader.read_event().map_err(|_| unsafe_file())? {
            Event::Start(element) | Event::Empty(element) => {
                if !has_root && !is_square_root(&element) {
                    return Err(unsafe_file());
                }
                has_root = true;
                if !is_inert(&element) {
                    return Err(unsafe_file());
                }
            }
            Event::DocType(_) | Event::PI(_) => return Err(unsafe_file()),
            Event::Eof => break,
            _ => {}
        }
    }
    if has_root { Ok(()) } else { Err(unsafe_file()) }
}

fn is_square_root(element: &BytesStart<'_>) -> bool {
    element.local_name().as_ref() == "svg"
        && element
            .attributes()
            .flatten()
            .any(|attribute| attribute.key.as_ref() == "viewBox" && is_square_box(&attribute.value))
}

fn is_square_box(view_box: &str) -> bool {
    let numbers: Vec<f64> = view_box
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    matches!(numbers.as_slice(), [_, _, width, height] if *width > 0.0 && width == height)
}

fn is_inert(element: &BytesStart<'_>) -> bool {
    let name = element.local_name();
    let active = [
        "script",
        "foreignObject",
        "iframe",
        "handler",
        "set",
        "animate",
        "animateMotion",
        "animateTransform",
    ];
    if active.iter().any(|tag| name.as_ref() == *tag) {
        return false;
    }
    element.attributes().all(|attribute| {
        attribute.is_ok_and(|attribute| {
            let key = attribute.key.local_name();
            let is_handler = key.as_ref().starts_with("on");
            let is_outside = key.as_ref() == "href" && !attribute.value.starts_with('#');
            !is_handler && !is_outside
        })
    })
}

fn refused(path: &str, reason: &str) -> PluginError {
    PluginError::InvalidPackage(format!("{path} {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect fill="url(#a)" width="24" height="24"/></svg>"##;

    fn png(width: u32, height: u32) -> Result<Vec<u8>> {
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(width, height)
            .write_to(&mut bytes, ImageFormat::Png)
            .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
        Ok(bytes.into_inner())
    }

    #[test]
    fn only_inert_square_svg_icons_pass() -> Result<()> {
        assert_eq!(
            describe(Role::Icon, "assets/icon.svg", ICON.as_bytes())?.media_type,
            "image/svg+xml"
        );
        for bad in [
            ICON.replace("<rect", "<script/><rect"),
            ICON.replace("width=\"24\"", "onload=\"x()\""),
            ICON.replace("url(#a)", "url(https://example.test/a)"),
            ICON.replace("<rect", "<image href=\"https://example.test/a.png\"/><rect"),
            ICON.replace("0 0 24 24", "0 0 48 24"),
            format!("<!DOCTYPE svg>{ICON}"),
            ICON.replace("<rect", "<animate attributeName=\"href\"/><rect"),
            ICON.replace("<rect", "<animateMotion/><rect"),
            ICON.replace("<rect", "<animateTransform/><rect"),
            ICON.replace("fill=\"url(#a)\"", "style=\"background:\\75rl(x)\""),
            ICON.replace("fill=\"url(#a)\"", "style=\"background:&#92;75rl(x)\""),
        ] {
            assert!(describe(Role::Icon, "assets/icon.svg", bad.as_bytes()).is_err());
        }
        Ok(())
    }

    #[test]
    fn pictures_and_videos_keep_their_limits_and_hashes() -> Result<()> {
        let shot = png(640, 360)?;
        let entry = describe(Role::Screenshot, "assets/a.png", &shot)?;
        verify(Role::Screenshot, &entry, &shot)?;
        assert!(verify(Role::Screenshot, &entry, &png(641, 360)?).is_err());
        assert!(describe(Role::Screenshot, "assets/a.png", &png(320, 200)?).is_err());
        assert!(describe(Role::Icon, "assets/i.png", &png(128, 129)?).is_err());
        assert!(describe(Role::Video, "assets/v.mp4", b"not a video").is_err());
        assert!(describe(Role::Video, "assets/v.mp4", b"\0\0\0\x18ftypmp42").is_ok());
        assert!(describe(Role::Screenshot, "assets/a.gif", &shot).is_err());
        Ok(())
    }
}

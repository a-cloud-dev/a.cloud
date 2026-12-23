use std::collections::BTreeMap;

use acloud_core::plugins::{AssetVariant, ComponentPage, StoredAsset};
use acloud_plugins::PluginError;
use acloud_plugins::package::{PackagePage, asset_media_type};
use bytes::Bytes;

pub(crate) const SEAL: &str = include_str!("../../../resources/js/remote/surface/seal.js");

pub(crate) struct StoredPage {
    pub(crate) page: ComponentPage,
    pub(crate) files: Vec<Bytes>,
}

pub(crate) fn stored_page(
    page: &PackagePage,
    content: &BTreeMap<String, Vec<u8>>,
) -> Result<StoredPage, PluginError> {
    let manifest = serde_json::to_value(&page.manifest)
        .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
    let mut assets = Vec::new();
    let mut files = Vec::new();
    let mut listing = String::new();
    for path in &page.assets {
        let bytes = content
            .get(&format!("assets/{path}"))
            .ok_or_else(|| PluginError::InvalidPackage(format!("assets/{path}")))?;
        let media_type = asset_media_type(path)
            .ok_or_else(|| PluginError::InvalidPackage(format!("assets/{path}")))?;
        let served = served(media_type, bytes);
        listing.push_str(path);
        listing.push(' ');
        listing.push_str(&acloud_plugins::sha256_hex(&served));
        listing.push('\n');
        assets.push(StoredAsset {
            variant: AssetVariant::Sealed,
            path: path.clone(),
            media_type: media_type.to_owned(),
            blob_hash: blake3::hash(&served).to_hex().to_string(),
            size: i64::try_from(served.len()).unwrap_or(i64::MAX),
            br: None,
        });
        files.push(served);
    }
    Ok(StoredPage {
        page: ComponentPage {
            manifest,
            bundle_digest: acloud_plugins::sha256_hex(&page.bundle),
            bundle: page.bundle.clone(),
            assets_digest: (!assets.is_empty())
                .then(|| acloud_plugins::sha256_hex(listing.as_bytes())),
            assets,
        },
        files,
    })
}

const WORTH_COMPRESSING: usize = 1024;
const BROTLI_QUALITY: i32 = 9;
const BROTLI_WINDOW: i32 = 22;

pub(crate) fn precompressed(
    mut page: ComponentPage,
    mut files: Vec<Bytes>,
) -> (ComponentPage, Vec<Bytes>) {
    let smaller: Vec<Option<Vec<u8>>> = page
        .assets
        .iter()
        .zip(&files)
        .map(|(asset, bytes)| smaller(&asset.media_type, bytes))
        .collect();
    for (asset, compressed) in page.assets.iter_mut().zip(smaller) {
        let Some(compressed) = compressed else {
            continue;
        };
        asset.br = Some((
            blake3::hash(&compressed).to_hex().to_string(),
            i64::try_from(compressed.len()).unwrap_or(i64::MAX),
        ));
        files.push(compressed.into());
    }
    (page, files)
}

fn smaller(media_type: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let is_compressed_already = media_type.starts_with("image/") && media_type != "image/svg+xml"
        || matches!(media_type, "font/woff" | "font/woff2");
    if is_compressed_already || bytes.len() < WORTH_COMPRESSING {
        return None;
    }
    let compressed = brotli_of(bytes).ok()?;
    (compressed.len() < bytes.len() / 10 * 9).then_some(compressed)
}

pub(crate) fn brotli_of(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let settings = brotli::enc::BrotliEncoderParams {
        quality: BROTLI_QUALITY,
        lgwin: BROTLI_WINDOW,
        size_hint: bytes.len(),
        ..Default::default()
    };
    let mut compressed = Vec::new();
    let mut input = bytes;
    brotli::BrotliCompress(&mut input, &mut compressed, &settings)?;
    Ok(compressed)
}

fn served(media_type: &str, bytes: &[u8]) -> Bytes {
    if media_type.starts_with("text/javascript") {
        return [SEAL.as_bytes(), bytes].concat().into();
    }
    Bytes::copy_from_slice(bytes)
}

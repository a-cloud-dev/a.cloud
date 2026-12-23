use acloud_core::plugins::{AssetVariant, ComponentPage, StoredAsset};
use acloud_plugins::PluginError;
use acloud_plugins::package::{PackagePage, asset_media_type};
use bytes::Bytes;

pub(crate) const SEAL: &str = include_str!("../../../resources/js/remote/surface/seal.js");

pub(crate) struct StoredPage {
    pub(crate) page: ComponentPage,
    pub(crate) files: Vec<Bytes>,
}

pub(crate) fn stored_page(page: &PackagePage) -> Result<StoredPage, PluginError> {
    let manifest = serde_json::to_value(&page.manifest)
        .map_err(|error| PluginError::InvalidPackage(error.to_string()))?;
    let mut assets = Vec::new();
    let mut files = Vec::new();
    let mut listing = String::new();
    for (path, bytes) in &page.assets {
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

fn served(media_type: &str, bytes: &[u8]) -> Bytes {
    if media_type.starts_with("text/javascript") {
        return [SEAL.as_bytes(), bytes].concat().into();
    }
    Bytes::copy_from_slice(bytes)
}

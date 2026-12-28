use std::collections::BTreeMap;

use acloud_apps::{AssetVariant, Bundle, ComponentPage, StoredAsset};
use acloud_plugins::PluginError;
use acloud_plugins::package::{PackagePage, asset_media_type};
use bytes::Bytes;

pub(crate) struct StoredPage {
    pub(crate) page: ComponentPage,
    pub(crate) files: Vec<Bytes>,
}

pub(crate) fn stored_page(
    page: &PackagePage,
    content: &BTreeMap<String, Vec<u8>>,
    head: &str,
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
        let served = served(media_type, bytes, head);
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
            bundle: Bundle {
                plain: page.bundle.clone(),
                ..Bundle::default()
            },
            assets_digest: (!assets.is_empty())
                .then(|| acloud_plugins::sha256_hex(listing.as_bytes())),
            assets,
        },
        files,
    })
}

fn served(media_type: &str, bytes: &[u8], head: &str) -> Bytes {
    if media_type.starts_with("text/javascript") {
        return [head.as_bytes(), bytes].concat().into();
    }
    Bytes::copy_from_slice(bytes)
}

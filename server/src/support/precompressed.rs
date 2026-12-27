use acloud_apps::ComponentPage;
use bytes::Bytes;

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

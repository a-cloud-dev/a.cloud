use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;

const BROTLI_QUALITY: i32 = 9;
const BROTLI_WINDOW: i32 = 22;

pub fn brotli_of(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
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

pub fn gzip_of(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut compressed = GzEncoder::new(Vec::new(), Compression::best());
    compressed.write_all(bytes)?;
    compressed.finish()
}

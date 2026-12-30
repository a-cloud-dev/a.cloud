#![expect(clippy::unwrap_used)]

use std::io::Cursor;
use std::path::{Path, PathBuf};

use acloud_platform::PreviewPainter;
use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, ImageReader, Rgb, RgbImage};
use tempfile::TempDir;

use super::ChildPainter;

const SIDEWAYS: [u8; 36] = [
    0xFF, 0xE1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0, 0, b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0,
    0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
];

fn photo(width: u32, height: u32) -> RgbImage {
    let mut seed = 1_u32;
    RgbImage::from_fn(width, height, |x, y| {
        seed = seed.wrapping_mul(48_271).wrapping_add(1);
        let grain = u8::try_from(seed >> 27).unwrap();
        let shade = |of: u32| u8::try_from(of % 200).unwrap() + grain;
        Rgb([shade(x / 7), shade(y / 5), shade((x + y) / 11)])
    })
}

fn jpeg(picture: &RgbImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut bytes, 92);
    picture.write_with_encoder(encoder).unwrap();
    bytes
}

async fn drawn(folder: &TempDir, content: &str, mime: &str, bytes: &[u8]) -> Option<(u32, u32)> {
    let source: PathBuf = folder.path().join(content);
    std::fs::write(&source, bytes).unwrap();
    let picture = painted(folder.path(), &source, content, mime).await?;
    let reader = ImageReader::with_format(Cursor::new(picture), ImageFormat::WebP);
    Some(reader.into_dimensions().unwrap())
}

async fn painted(folder: &Path, source: &Path, content: &str, mime: &str) -> Option<Vec<u8>> {
    let painter = ChildPainter::new(folder.join("thumbnails"));
    assert!(painter.draws(mime, i64::try_from(8 << 20).unwrap()));
    painter.small(source, content, mime).await
}

#[tokio::test]
async fn a_phone_photo_gets_its_picture() {
    let folder = tempfile::tempdir().unwrap();
    let bytes = jpeg(&photo(4000, 3000));
    assert!((4 << 20..8 << 20).contains(&bytes.len()), "{}", bytes.len());

    let picture = drawn(&folder, "aa", "image/jpeg", &bytes).await;

    assert_eq!(picture, Some((1024, 768)));
}

#[tokio::test]
async fn a_photo_of_48_megapixels_gets_its_picture() {
    let folder = tempfile::tempdir().unwrap();
    let bytes = jpeg(&photo(8000, 6000));

    let picture = drawn(&folder, "bb", "image/jpeg", &bytes).await;

    assert_eq!(picture, Some((1024, 768)));
}

#[tokio::test]
async fn a_webp_gets_its_picture() {
    let folder = tempfile::tempdir().unwrap();
    let mut bytes = Cursor::new(Vec::new());
    photo(2000, 1000)
        .write_to(&mut bytes, ImageFormat::WebP)
        .unwrap();

    let picture = drawn(&folder, "cc", "image/webp", bytes.get_ref()).await;

    assert_eq!(picture, Some((1024, 512)));
}

#[tokio::test]
async fn a_photo_taken_sideways_stands_upright() {
    let folder = tempfile::tempdir().unwrap();
    let halves = RgbImage::from_fn(400, 200, |x, _| {
        Rgb(if x < 200 { [255, 0, 0] } else { [0, 0, 255] })
    });
    let mut bytes = jpeg(&halves);
    bytes.splice(2..2, SIDEWAYS);
    let source = folder.path().join("dd");
    std::fs::write(&source, &bytes).unwrap();

    let picture = painted(folder.path(), &source, "dd", "image/jpeg").await;
    let picture = image::load_from_memory(&picture.unwrap())
        .unwrap()
        .to_rgb8();

    assert_eq!(picture.dimensions(), (200, 400));
    assert!(picture.get_pixel(100, 50).0[0] > 200);
    assert!(picture.get_pixel(100, 350).0[2] > 200);
}

#[tokio::test]
async fn a_broken_photo_gets_none() {
    let folder = tempfile::tempdir().unwrap();
    let mut bytes = jpeg(&photo(400, 300));
    bytes.truncate(100);

    let picture = drawn(&folder, "ee", "image/jpeg", &bytes).await;

    assert_eq!(picture, None);
}

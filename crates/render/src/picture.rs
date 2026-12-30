use std::io::Cursor;

use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
};

use crate::{MAX_SOURCE_BYTES, RenderError};

pub const MAX_PICTURE_BYTES: u64 = 1024 * 1024;
const MAX_PICTURE_SIDE: u32 = 4096;
const MAX_DECODE_ALLOCATION: u64 = 256 * 1024 * 1024;
const MAX_ORIGINAL_PIXELS: u64 = 50_000_000;
const MAX_ORIGINAL_ALLOCATION: u64 = 768 * 1024 * 1024;
const MAX_ORIGINAL_SIDE: u32 = 20_000;

fn unsupported(reason: &str) -> RenderError {
    RenderError::Unsupported(reason.to_owned())
}

pub fn render_picture(bytes: &[u8], size: u32) -> Result<Vec<u8>, RenderError> {
    if bytes.len() as u64 > MAX_PICTURE_BYTES {
        return Err(unsupported("the picture is too large"));
    }
    let format = image::guess_format(bytes)
        .ok()
        .filter(|format| matches!(format, ImageFormat::Png | ImageFormat::Jpeg))
        .ok_or_else(|| unsupported("the picture is neither PNG nor JPEG"))?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PICTURE_SIDE);
    limits.max_image_height = Some(MAX_PICTURE_SIDE);
    limits.max_alloc = Some(MAX_DECODE_ALLOCATION);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| RenderError::Unsupported(error.to_string()))?;
    webp(decoded, size)
}

pub(crate) fn render_original(bytes: &[u8], size: u32) -> Result<Vec<u8>, RenderError> {
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(unsupported("the file is too large"));
    }
    let broken = |error: image::ImageError| RenderError::Unsupported(error.to_string());
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_ORIGINAL_SIDE);
    limits.max_image_height = Some(MAX_ORIGINAL_SIDE);
    limits.max_alloc = Some(MAX_ORIGINAL_ALLOCATION);
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(broken)?;
    let (width, height) = decoder.dimensions();
    let allocation = decoder.total_bytes();
    if u64::from(width) * u64::from(height) > MAX_ORIGINAL_PIXELS
        || allocation > MAX_ORIGINAL_ALLOCATION
    {
        return Err(unsupported("the picture has too many pixels"));
    }
    let orientation = decoder.orientation().map_err(broken)?;
    let decoded = DynamicImage::from_decoder(decoder).map_err(broken)?;
    let mut fitted = fitted(decoded, size);
    fitted.apply_orientation(orientation);
    encoded(&fitted)
}

pub(crate) fn webp(decoded: DynamicImage, size: u32) -> Result<Vec<u8>, RenderError> {
    encoded(&fitted(decoded, size))
}

fn fitted(decoded: DynamicImage, size: u32) -> DynamicImage {
    if decoded.width() <= size && decoded.height() <= size {
        decoded
    } else {
        decoded.resize(size, size, FilterType::Triangle)
    }
}

fn encoded(fitted: &DynamicImage) -> Result<Vec<u8>, RenderError> {
    let pixels = fitted.to_rgba8();
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .write_image(
            &pixels,
            pixels.width(),
            pixels.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|error| RenderError::Failed(error.to_string()))?;
    Ok(out)
}

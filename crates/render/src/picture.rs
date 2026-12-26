use std::io::Cursor;

use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageFormat, ImageReader, Limits};

use crate::RenderError;

pub const MAX_PICTURE_BYTES: u64 = 1024 * 1024;
const MAX_PICTURE_SIDE: u32 = 4096;
const MAX_DECODE_ALLOCATION: u64 = 256 * 1024 * 1024;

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

pub(crate) fn webp(decoded: DynamicImage, size: u32) -> Result<Vec<u8>, RenderError> {
    let fitted = if decoded.width() <= size && decoded.height() <= size {
        decoded
    } else {
        decoded.resize(size, size, FilterType::Triangle)
    };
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

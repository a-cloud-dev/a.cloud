use std::io::Cursor;

use acloud_base::{Error, Result};
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};

const MAX_SIDE: u32 = 8192;
const MAX_ALLOC: u64 = 128 * 1024 * 1024;
const AVATAR_SIDE: u32 = 256;
const LOGO_SIDE: u32 = 512;

fn decode(bytes: &[u8], field: &'static str) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Error::invalid(field, "this is not a picture"))?;
    let allowed = matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    );
    if !allowed {
        return Err(Error::invalid(field, "use a png, jpeg or webp picture"));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| Error::invalid(field, "the picture cannot be read"))
}

fn png(image: &DynamicImage, field: &'static str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|_| Error::invalid(field, "the picture cannot be stored"))?;
    Ok(out)
}

pub fn square_avatar(bytes: &[u8]) -> Result<Vec<u8>> {
    let image =
        decode(bytes, "avatar")?.resize_to_fill(AVATAR_SIDE, AVATAR_SIDE, FilterType::Lanczos3);
    png(&image, "avatar")
}

pub fn logo(bytes: &[u8]) -> Result<Vec<u8>> {
    let image = decode(bytes, "logo")?;
    let fitted = if image.width() > LOGO_SIDE || image.height() > LOGO_SIDE {
        image.resize(LOGO_SIDE, LOGO_SIDE, FilterType::Lanczos3)
    } else {
        image
    };
    png(&fitted, "logo")
}

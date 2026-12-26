use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};

const MAX_SIDE: u32 = 8192;
const MAX_ALLOC: u64 = 128 * 1024 * 1024;
const AVATAR_SIDE: u32 = 256;
const LOGO_SIDE: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("this is not a picture")]
    NoPicture,
    #[error("use a png, jpeg or webp picture")]
    OtherFormat,
    #[error("the picture cannot be read")]
    Unreadable,
    #[error("the picture cannot be stored")]
    NotWritten,
}

pub fn square_avatar(bytes: &[u8]) -> Result<Vec<u8>, PictureError> {
    let picture = decode(bytes)?;
    png(&picture.resize_to_fill(AVATAR_SIDE, AVATAR_SIDE, FilterType::Lanczos3))
}

pub fn logo(bytes: &[u8]) -> Result<Vec<u8>, PictureError> {
    let picture = decode(bytes)?;
    if picture.width() <= LOGO_SIDE && picture.height() <= LOGO_SIDE {
        return png(&picture);
    }
    png(&picture.resize(LOGO_SIDE, LOGO_SIDE, FilterType::Lanczos3))
}

fn decode(bytes: &[u8]) -> Result<DynamicImage, PictureError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| PictureError::NoPicture)?;
    let is_known = matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    );
    if !is_known {
        return Err(PictureError::OtherFormat);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    reader.decode().map_err(|_| PictureError::Unreadable)
}

fn png(picture: &DynamicImage) -> Result<Vec<u8>, PictureError> {
    let mut out = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|_| PictureError::NotWritten)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32) -> Vec<u8> {
        png(&DynamicImage::new_rgb8(width, height)).unwrap_or_default()
    }

    fn sides(png: Result<Vec<u8>, PictureError>) -> Option<(u32, u32)> {
        let decoded = decode(&png.ok()?).ok()?;
        Some((decoded.width(), decoded.height()))
    }

    #[test]
    fn an_avatar_is_square_and_a_logo_keeps_its_shape() {
        assert_eq!(sides(square_avatar(&picture(600, 300))), Some((256, 256)));
        assert_eq!(sides(logo(&picture(900, 300))), Some((512, 171)));
        assert_eq!(sides(logo(&picture(40, 30))), Some((40, 30)));
    }

    #[test]
    fn what_is_no_picture_or_too_wide_is_refused() {
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>";
        assert_eq!(logo(svg), Err(PictureError::OtherFormat));
        assert_eq!(
            square_avatar(&picture(MAX_SIDE + 1, 1)),
            Err(PictureError::Unreadable)
        );
        assert_eq!(logo(&picture(8, 8)[..20]), Err(PictureError::Unreadable));
    }
}

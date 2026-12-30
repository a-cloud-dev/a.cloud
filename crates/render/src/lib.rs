mod own;
mod pdf;
mod picture;
mod sandbox;
mod text;
mod thumbnails;

use std::io::Read;

use picture::render_original;

pub use acloud_sandbox::Protection;
pub use own::{PictureError, logo, square_avatar};
pub use pdf::render_pdf;
pub use picture::{MAX_PICTURE_BYTES, render_picture};
pub use sandbox::{available, child_program, render_in_child, render_with};
pub use text::pdf_from_text;
pub use thumbnails::{NoThumbnail, ThumbnailError, Thumbnails, Visitor, Wanted, can_thumbnail};

pub const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
pub const CHILD_BINARY: &str = "acloud-render";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Text,
    Picture,
    Original,
}

impl Kind {
    pub const fn argument(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Text => "text",
            Self::Picture => "picture",
            Self::Original => "original",
        }
    }

    pub fn from_argument(argument: &str) -> Option<Self> {
        match argument {
            "pdf" => Some(Self::Pdf),
            "text" => Some(Self::Text),
            "picture" => Some(Self::Picture),
            "original" => Some(Self::Original),
            _ => None,
        }
    }

    pub fn of_mime(mime: &str) -> Option<Self> {
        match mime.split(';').next().unwrap_or_default().trim() {
            "application/pdf" => Some(Self::Pdf),
            "text/plain" | "text/markdown" => Some(Self::Text),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("the file cannot be rendered: {0}")]
    Unsupported(String),
    #[error("the renderer failed: {0}")]
    Failed(String),
    #[error("the renderer took too long")]
    TimedOut,
    #[error("the renderer could not run")]
    Io(#[from] std::io::Error),
}

pub fn render_stream(kind: Kind, input: impl Read, size: u32) -> Result<Vec<u8>, RenderError> {
    match kind {
        Kind::Pdf => {
            let mut bytes = Vec::new();
            input.take(MAX_SOURCE_BYTES + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_SOURCE_BYTES {
                return Err(RenderError::Unsupported("the file is too large".to_owned()));
            }
            render_pdf(bytes, size)
        }
        Kind::Text => {
            let mut head = Vec::new();
            input.take(text::HEAD_BYTES).read_to_end(&mut head)?;
            render_pdf(pdf_from_text(&head), size)
        }
        Kind::Picture => {
            let mut bytes = Vec::new();
            input.take(MAX_PICTURE_BYTES + 1).read_to_end(&mut bytes)?;
            render_picture(&bytes, size)
        }
        Kind::Original => {
            let mut bytes = Vec::new();
            input.take(MAX_SOURCE_BYTES + 1).read_to_end(&mut bytes)?;
            render_original(&bytes, size)
        }
    }
}

impl From<acloud_sandbox::Error> for RenderError {
    fn from(error: acloud_sandbox::Error) -> Self {
        match error {
            acloud_sandbox::Error::TimedOut => Self::TimedOut,
            acloud_sandbox::Error::Io(error) => Self::Io(error),
        }
    }
}

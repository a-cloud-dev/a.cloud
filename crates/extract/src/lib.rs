mod ooxml;
mod pdf;
mod sandbox;

use std::io::Read;

pub use sandbox::{child_program, extract_in_child, extract_with};

pub const CHILD_BINARY: &str = "acloud-extract";
pub const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Docx,
    Xlsx,
    Pptx,
}

impl Kind {
    pub const fn argument(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Xlsx => "xlsx",
            Self::Pptx => "pptx",
        }
    }

    pub fn from_argument(argument: &str) -> Option<Self> {
        match argument {
            "pdf" => Some(Self::Pdf),
            "docx" => Some(Self::Docx),
            "xlsx" => Some(Self::Xlsx),
            "pptx" => Some(Self::Pptx),
            _ => None,
        }
    }

    pub fn of(name: &str, mime: &str) -> Option<Self> {
        let extension = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
        match (mime, extension.as_deref()) {
            ("application/pdf", _) | (_, Some("pdf")) => Some(Self::Pdf),
            (m, _) if m.ends_with("wordprocessingml.document") => Some(Self::Docx),
            (m, _) if m.ends_with("spreadsheetml.sheet") => Some(Self::Xlsx),
            (m, _) if m.ends_with("presentationml.presentation") => Some(Self::Pptx),
            (_, Some("docx")) => Some(Self::Docx),
            (_, Some("xlsx")) => Some(Self::Xlsx),
            (_, Some("pptx")) => Some(Self::Pptx),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    #[error("the file cannot be read: {0}")]
    Unsupported(String),
    #[error("the extractor failed: {0}")]
    Failed(String),
    #[error("the extractor took too long")]
    TimedOut,
    #[error("the extractor could not run")]
    Io(#[from] std::io::Error),
}

impl From<acloud_sandbox::Error> for ExtractError {
    fn from(error: acloud_sandbox::Error) -> Self {
        match error {
            acloud_sandbox::Error::TimedOut => Self::TimedOut,
            acloud_sandbox::Error::Io(error) => Self::Io(error),
        }
    }
}

pub fn extract_stream(kind: Kind, input: impl Read) -> Result<String, ExtractError> {
    let mut bytes = Vec::new();
    input.take(MAX_SOURCE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(ExtractError::Unsupported(
            "the file is too large".to_owned(),
        ));
    }
    let mut text = match kind {
        Kind::Pdf => pdf::text(bytes)?,
        Kind::Docx | Kind::Xlsx | Kind::Pptx => ooxml::text(kind, bytes)?,
    };
    if text.len() > MAX_TEXT_BYTES {
        let mut end = MAX_TEXT_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    Ok(text)
}

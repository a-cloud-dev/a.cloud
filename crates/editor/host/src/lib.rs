#[cfg(feature = "document")]
mod anchor;
mod classify;
#[cfg(any(feature = "spreadsheet", feature = "presentation"))]
mod command_text;
#[cfg(feature = "document")]
mod committed;
#[cfg(feature = "document")]
mod diff;
mod error;
mod host;
mod kind;
mod merge;
mod policy;
mod rels;

#[cfg(feature = "document")]
mod document;
#[cfg(feature = "pdf")]
mod pdf;
#[cfg(feature = "pdf")]
mod pdf_commands;
#[cfg(feature = "pdf")]
mod pdf_content_text;
#[cfg(feature = "pdf")]
mod pdf_exec;
#[cfg(feature = "pdf")]
mod pdf_ids;
#[cfg(feature = "pdf")]
mod pdf_ocr_copy;
#[cfg(feature = "pdf")]
mod pdf_pages;
#[cfg(feature = "pdf")]
mod pdf_text;
#[cfg(feature = "pdf")]
mod pdf_view;
#[cfg(feature = "presentation")]
mod presentation;
#[cfg(feature = "presentation")]
mod presentation_collab;
#[cfg(feature = "presentation")]
mod presentation_view;
#[cfg(feature = "spreadsheet")]
mod spreadsheet;
#[cfg(feature = "spreadsheet")]
mod spreadsheet_collab;
#[cfg(feature = "spreadsheet")]
mod spreadsheet_view;

pub use classify::collab_class;
pub use error::EditorError;
pub use host::{CommandDescriptor, CommittedOp, Editor, Outcome, PendingOp, Raster};
pub use kind::{Kind, open};
pub use merge::merge_package;
pub use policy::{Refusal, refusal};

#[cfg(feature = "document")]
pub use anchor::Anchor;
#[cfg(feature = "document")]
pub use document::DocumentEditor;
#[cfg(feature = "pdf")]
pub use pdf::PdfEditor;
#[cfg(feature = "presentation")]
pub use presentation::PresentationEditor;
#[cfg(feature = "spreadsheet")]
pub use spreadsheet::SpreadsheetEditor;

#[cfg(any(feature = "document", feature = "presentation"))]
pub fn add_font(bytes: Vec<u8>) -> usize {
    let mut added = 0;
    #[cfg(feature = "document")]
    {
        added += wordcraft_fonts::FontDb::global().add_font(bytes.clone());
    }
    #[cfg(feature = "presentation")]
    {
        added += deckcraft_fonts::FontDb::global().add_font(bytes.clone());
    }
    let _ = &bytes;
    added
}

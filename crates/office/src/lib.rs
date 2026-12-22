mod blank;
mod child;
mod content_types;
mod docx;
mod editor_child;
mod engine;
mod error;
mod limits;
mod model;
mod package;
mod pptx;
mod rels;
mod xlsx;
mod xml;

pub use acloud_editor_protocol::Op as EditorOp;
pub use child::{
    CHILD_BINARY, Saved, blank_in_child, child_program, open_in_child, run as run_child,
    save_in_child,
};
pub use editor_child::{EDITOR_BINARY, checkpoint_in_child, editor_program};
pub use engine::{
    OpenMeta, Opened, blank as blank_file, frame_open, frame_saved, open, save, split_open,
    split_saved,
};
pub use error::{OfficeError, Result};
pub use limits::Limits;
pub use model::*;
pub use package::Package;
pub use xml::{canonical, parse_xml};

pub fn semantic_eq(left: &str, right: &str) -> bool {
    let limits = Limits::STANDARD;
    match (parse_xml(left, &limits), parse_xml(right, &limits)) {
        (Ok(a), Ok(b)) => docx::normalized(&a) == docx::normalized(&b),
        _ => false,
    }
}

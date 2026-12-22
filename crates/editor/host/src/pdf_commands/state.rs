use super::Spec;
use crate::host::CommandDescriptor;
use crate::pdf_content_text::{LIST, REPLACE, is_local_command, refusal as content_text_refusal};
use crate::pdf_ocr_copy::{COPY, PLAN, RASTER, refusal as scan_refusal};
use crate::pdf_text::TextState;
use pdfcraft_engine::Document;

pub(crate) fn crop_refusal(doc: &Document) -> Option<&'static str> {
    if doc.is_signed() {
        Some("cropping is unavailable for signed PDFs")
    } else if !doc.allows_assembly() {
        Some("the document does not allow page changes")
    } else {
        None
    }
}

fn disabled(
    spec: &Spec,
    doc: Option<&Document>,
    text: &TextState,
    scan_refusal: Option<&'static str>,
) -> Option<&'static str> {
    let Some(doc) = doc else {
        return Some("no document");
    };
    match spec.id {
        "edit.undo" if doc.can_undo().is_none() => Some("nothing to undo"),
        "edit.redo" if doc.can_redo().is_none() => Some("nothing to redo"),
        "find.next" | "find.previous" | "find.clear" if !text.has_search() => Some("no search"),
        "annot.highlight" | "annot.underline" | "annot.strikeout" if !text.has_selection() => {
            Some("no text selected")
        }
        "select.clear" if !text.has_selection() => Some("no selection"),
        "edit.copy" if !text.has_selection() => Some("no text selected"),
        "redact.apply" | "redact.clear" if doc.redaction_marks() == 0 => Some("no redaction marks"),
        "form.fill" | "form.reset" if doc.form.is_empty() => {
            Some("the document has no form fields")
        }
        PLAN | RASTER | COPY => scan_refusal,
        LIST | REPLACE => content_text_refusal(doc),
        "page.crop" | "page.resetCrop" => crop_refusal(doc),
        "page.rotate" | "page.delete" | "page.move" | "page.insertBlank" | "page.insertFrom"
            if !doc.allows_assembly() =>
        {
            Some("the document does not allow page changes")
        }
        "page.extract" if !doc.allows_page_extraction() => {
            Some("the document does not allow extraction")
        }
        id if spec.edits && id.starts_with("annot.") && !doc.allows_annotation() => {
            Some("the document does not allow comments")
        }
        _ => None,
    }
}

pub(crate) fn descriptors(doc: Option<&Document>, text: &TextState) -> Vec<CommandDescriptor> {
    let scan_refusal = doc.and_then(scan_refusal);
    super::all()
        .iter()
        .map(|spec| descriptor(spec, doc, disabled(spec, doc, text, scan_refusal)))
        .collect()
}

fn descriptor(
    spec: &Spec,
    doc: Option<&Document>,
    mut reason: Option<&'static str>,
) -> CommandDescriptor {
    if reason.is_none() && spec.edits && doc.is_some_and(|d| !d.editable()) {
        reason = Some("the document cannot be edited");
    }
    CommandDescriptor {
        id: spec.id.into(),
        label: spec.label.into(),
        location: spec.location.into(),
        shortcut: spec.shortcut.into(),
        params: spec.params.into(),
        enabled: reason.is_none(),
        disabled_reason: reason.map(Into::into),
        replayable: spec.edits,
        local_only: !spec.edits || is_local_command(spec.id),
        collab: spec.class.into(),
    }
}

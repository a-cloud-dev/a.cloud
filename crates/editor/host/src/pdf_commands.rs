use crate::host::CommandDescriptor;
use crate::pdf_content_text::{LIST, REPLACE, is_local_command, refusal as content_text_refusal};
use crate::pdf_text::TextState;
use pdfcraft_engine::Document;

pub(crate) struct Spec {
    pub id: &'static str,
    pub label: &'static str,
    pub location: &'static str,
    pub shortcut: &'static str,
    pub params: &'static str,
    pub edits: bool,
    pub class: &'static str,
}

const fn spec(
    id: &'static str,
    label: &'static str,
    location: &'static str,
    shortcut: &'static str,
    params: &'static str,
    edits: bool,
    class: &'static str,
) -> Spec {
    Spec {
        id,
        label,
        location,
        shortcut,
        params,
        edits,
        class,
    }
}

const PAGES_ONLY: &str = "{\"pages\": number[]}";
const MARKUP: &str = "{ page?, quads?, color?, opacity?, time? }";
const SHAPE: &str = "{ page, rect, color?, width?, fill?, opacity?, time? }";

static COMMANDS: &[Spec] = &[
    spec(
        LIST,
        "Read editable PDF lines",
        "Document › Native text",
        "",
        r#"{ "page": number, "includeViewRects"?: boolean }"#,
        false,
        "local",
    ),
    spec(
        REPLACE,
        "Edit existing PDF text",
        "Document › Native text",
        "",
        r#"{ "page": number, "line": number, "expectedRevision": number, "expectedText": string, "baseline": [number, number], "text": string }"#,
        true,
        "local",
    ),
    spec(
        "edit.undo",
        "Undo",
        "Home › History",
        "Mod+Z",
        "{}",
        false,
        "local",
    ),
    spec(
        "edit.redo",
        "Redo",
        "Home › History",
        "Mod+Shift+Z / Mod+Y",
        "{}",
        false,
        "local",
    ),
    spec(
        "select.text",
        "Select Text",
        "Home › Selection",
        "",
        "{\"page\": number, \"x0\": number, \"y0\": number, \"x1\": number, \"y1\": number}",
        false,
        "local",
    ),
    spec(
        "select.clear",
        "Clear Selection",
        "Home › Selection",
        "Escape",
        "{}",
        false,
        "local",
    ),
    spec(
        "select.word",
        "Select Word",
        "Home › Selection",
        "",
        "{\"page\": number, \"x\": number, \"y\": number}",
        false,
        "local",
    ),
    spec(
        "edit.copy",
        "Copy Text",
        "Home › Selection",
        "Mod+C",
        "{}",
        false,
        "local",
    ),
    spec(
        "find.search",
        "Find",
        "Home › Search",
        "Mod+F",
        "{ query, caseSensitive?, wholeWords? }",
        false,
        "local",
    ),
    spec(
        "find.next",
        "Find Next",
        "Home › Search",
        "F3",
        "{}",
        false,
        "local",
    ),
    spec(
        "find.previous",
        "Find Previous",
        "Home › Search",
        "Shift+F3",
        "{}",
        false,
        "local",
    ),
    spec(
        "find.clear",
        "Clear Search",
        "Home › Search",
        "",
        "{}",
        false,
        "local",
    ),
    spec(
        "annot.highlight",
        "Highlight",
        "Comment › Markup",
        "",
        MARKUP,
        true,
        "anchored",
    ),
    spec(
        "annot.underline",
        "Underline",
        "Comment › Markup",
        "",
        MARKUP,
        true,
        "anchored",
    ),
    spec(
        "annot.strikeout",
        "Strike Through",
        "Comment › Markup",
        "",
        MARKUP,
        true,
        "anchored",
    ),
    spec(
        "annot.note",
        "Sticky Note",
        "Comment › Notes",
        "",
        "{ page, x, y, text, time? }",
        true,
        "anchored",
    ),
    spec(
        "annot.freetext",
        "Free Text",
        "Comment › Notes",
        "",
        "{ page, rect, text, fontSize?, color?, time? }",
        true,
        "anchored",
    ),
    spec(
        "annot.ink",
        "Draw",
        "Comment › Draw",
        "",
        "{ page, strokes, color?, width?, time? }",
        true,
        "anchored",
    ),
    spec(
        "annot.rectangle",
        "Rectangle",
        "Comment › Shapes",
        "",
        SHAPE,
        true,
        "anchored",
    ),
    spec(
        "annot.oval",
        "Oval",
        "Comment › Shapes",
        "",
        SHAPE,
        true,
        "anchored",
    ),
    spec(
        "annot.line",
        "Line",
        "Comment › Shapes",
        "",
        "{ page, from, to, arrow?, color?, width?, time? }",
        true,
        "anchored",
    ),
    spec(
        "annot.delete",
        "Delete Comment",
        "Comment › Edit",
        "Delete",
        "{\"@ref\": string}",
        true,
        "exclusive",
    ),
    spec(
        "annot.contents",
        "Edit Comment Text",
        "Comment › Edit",
        "",
        "{\"@ref\": string, \"text\": string}",
        true,
        "exclusive",
    ),
    spec(
        "form.fill",
        "Fill Field",
        "Forms › Fill",
        "",
        "{\"name\": string, \"value\": string}",
        true,
        "anchored",
    ),
    spec(
        "form.reset",
        "Clear Form",
        "Forms › Fill",
        "",
        "{ names? }",
        true,
        "exclusive",
    ),
    spec(
        "page.select",
        "Select Pages",
        "Pages › Arrange",
        "",
        PAGES_ONLY,
        false,
        "local",
    ),
    spec(
        "page.rotate",
        "Rotate Pages",
        "Pages › Arrange",
        "",
        "{ pages, degrees }",
        true,
        "exclusive",
    ),
    spec(
        "page.delete",
        "Delete Pages",
        "Pages › Arrange",
        "",
        "{ pages }",
        true,
        "exclusive",
    ),
    spec(
        "page.move",
        "Move Pages",
        "Pages › Arrange",
        "",
        "{\"pages\": number[], \"to\": number}",
        true,
        "exclusive",
    ),
    spec(
        "page.insertBlank",
        "Insert Blank Page",
        "Pages › Insert",
        "",
        "{ at, width?, height? }",
        true,
        "exclusive",
    ),
    spec(
        "page.insertFrom",
        "Insert Pages From File",
        "Pages › Insert",
        "",
        "{\"bytes\": string, \"at\": number}",
        true,
        "exclusive",
    ),
    spec(
        "page.crop",
        "Crop Pages",
        "Pages › Arrange",
        "",
        r#"{ "pages"?: number[], "margins": { "left": number, "bottom": number, "right": number, "top": number } }"#,
        true,
        "exclusive",
    ),
    spec(
        "page.resetCrop",
        "Reset Crop",
        "Pages › Arrange",
        "",
        PAGES_ONLY,
        true,
        "exclusive",
    ),
    spec(
        "page.extract",
        "Extract Pages",
        "Pages › Extract",
        "",
        "{ pages }",
        false,
        "local",
    ),
    spec(
        "redact.mark",
        "Mark for Redaction",
        "Redact › Redaction",
        "",
        "{ page?, quads?, rect?, overlay?, time? }",
        true,
        "anchored",
    ),
    spec(
        "redact.apply",
        "Apply Redactions",
        "Redact › Redaction",
        "",
        "{ pages? }",
        true,
        "exclusive",
    ),
    spec(
        "redact.clear",
        "Remove Redaction Marks",
        "Redact › Redaction",
        "",
        "{}",
        true,
        "exclusive",
    ),
];

pub(crate) fn all() -> &'static [Spec] {
    COMMANDS
}

pub(crate) fn find(id: &str) -> Option<&'static Spec> {
    COMMANDS.iter().find(|s| s.id == id)
}

pub(crate) fn crop_refusal(doc: &Document) -> Option<&'static str> {
    if doc.is_signed() {
        Some("cropping is unavailable for signed PDFs")
    } else if !doc.allows_assembly() {
        Some("the document does not allow page changes")
    } else {
        None
    }
}

fn disabled(spec: &Spec, doc: Option<&Document>, text: &TextState) -> Option<&'static str> {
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

pub(crate) fn descriptor(
    spec: &Spec,
    doc: Option<&Document>,
    text: &TextState,
) -> CommandDescriptor {
    let mut reason = disabled(spec, doc, text);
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
        // The shared chrome uses replayable as its mutation/read-only gate. The
        // local collab class and run_remote refusal prevent network replay.
        replayable: spec.edits,
        local_only: !spec.edits || is_local_command(spec.id),
        collab: spec.class.into(),
    }
}

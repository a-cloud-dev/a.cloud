use crate::EditorError;
use crate::pdf::{PdfEditor, command_error};
use pdfcraft_engine::{Document, Edit, Session, TextLine};
use pdfcraft_render::PageInfo;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_ROW: usize = 160;
const MAX_PAGE_ROWS: usize = 2000;
pub(crate) const LIST: &str = "contentText.lines";
pub(crate) const REPLACE: &str = "contentText.replaceLine";

pub(crate) fn is_local_command(id: &str) -> bool {
    matches!(id, LIST | REPLACE)
}

#[derive(Debug)]
struct SourceRow<'a> {
    pub page: usize,
    pub line: usize,
    pub text: &'a str,
    pub baseline: [f64; 2],
}

fn eligible(pdf: &Document) -> bool {
    !pdf.info.encrypted
        && pdf.permissions().is_none()
        && pdf.allows_modification()
        && pdf.allows_copying()
        && !pdf.is_signed()
        && pdf.signatures.is_empty()
        && pdf.info.xfa.is_none()
        && pdf.repair_log().is_empty()
        && pdf.form.is_empty()
}

pub(crate) fn refusal(pdf: &Document) -> Option<&'static str> {
    if pdf.bytes.len() > MAX_BYTES {
        return Some("PDF exceeds the native text edit limit");
    }
    (!eligible(pdf)).then_some("native text editing is unavailable for this PDF")
}

fn compatible(row: &TextLine) -> bool {
    matches!(row.base_font.as_str(), "Courier" | "Helvetica")
        && row.decodable
        && !row.visual_order
        && !row.bold
        && !row.italic
        && simple_text(&row.text)
        && row.rect[0] < row.rect[2]
        && row.rect[1] < row.rect[3]
        && row.rect.iter().all(|coordinate| coordinate.is_finite())
        && row
            .baseline()
            .iter()
            .all(|coordinate| coordinate.is_finite())
}

fn clear_of_neighbors(row: &TextLine, index: usize, lines: &[TextLine]) -> bool {
    !lines
        .iter()
        .enumerate()
        .any(|(i, other)| i != index && overlaps(row.rect, other.rect))
}

fn simple_text(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_ROW
        && text.trim() == text
        && text.bytes().all(|c| (b' '..=b'~').contains(&c))
}

fn same_coordinates<const N: usize>(a: [f64; N], b: [f64; N]) -> bool {
    a.into_iter()
        .zip(b)
        .all(|(a, b)| a.is_finite() && b.is_finite() && (a - b).abs() <= 0.02)
}

fn fits_source_rect(inner: [f64; 4], outer: [f64; 4]) -> bool {
    inner.into_iter().all(f64::is_finite)
        && inner[0] < inner[2]
        && inner[1] < inner[3]
        && inner[0] >= outer[0] - 0.02
        && inner[1] >= outer[1] - 0.02
        && inner[2] <= outer[2] + 0.02
        && inner[3] <= outer[3] + 0.02
}

fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn verify_replacement(
    bytes: Arc<Vec<u8>>,
    source: SourceRow<'_>,
    replacement: &str,
) -> Result<(), String> {
    if bytes.len() > MAX_BYTES || !bytes.starts_with(b"%PDF-") {
        return Err("unsupported PDF input".into());
    }
    if !simple_text(source.text) || !simple_text(replacement) || source.text == replacement {
        return Err("only a changed, printable ASCII line is supported".into());
    }
    let mut session = Session::new();
    session.set_javascript(false);
    let id = session
        .open_new("content-preview.pdf", bytes)
        .map_err(|error| error.to_string())?;
    let pdf = session.get(id).ok_or("PDF unavailable")?;
    if !eligible(pdf) || source.page >= pdf.info.pages.len() {
        return Err("PDF not eligible for native content edits".into());
    }
    let page_count = pdf.info.pages.len();
    let annotation_count = pdf.info.annotations.len();
    let before = pdf.text_lines(source.page);
    let row = before
        .get(source.line)
        .ok_or("source row no longer exists")?;
    if row.text != source.text || !same_coordinates(row.baseline(), source.baseline) {
        return Err("stale source row".into());
    }
    if before.len() > MAX_PAGE_ROWS
        || !compatible(row)
        || !clear_of_neighbors(row, source.line, &before)
    {
        return Err("source layout or font not supported".into());
    }
    session
        .apply(
            id,
            Edit::EditTextLine {
                page: source.page,
                line: source.line,
                text: replacement.to_owned(),
            },
        )
        .map_err(|error| error.to_string())?;
    let bytes = session.save_bytes(id).map_err(|error| error.to_string())?;
    session
        .check_save(id, &bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("edited PDF exceeds size limit".into());
    }

    let mut expected = before;
    expected[source.line].text = replacement.to_owned();
    verify_reopened(
        bytes,
        source.page,
        page_count,
        annotation_count,
        source.line,
        &expected,
    )
}

fn verify_reopened(
    bytes: Arc<Vec<u8>>,
    page: usize,
    page_count: usize,
    annotation_count: usize,
    edited_line: usize,
    expected: &[TextLine],
) -> Result<(), String> {
    let mut check = Session::new();
    check.set_javascript(false);
    let id = check
        .open_new("content-check.pdf", Arc::clone(&bytes))
        .map_err(|error| error.to_string())?;
    let pdf = check.get(id).ok_or("edited PDF unavailable")?;
    let after = pdf.text_lines(page);
    if !eligible(pdf)
        || pdf.info.pages.len() != page_count
        || pdf.info.annotations.len() != annotation_count
        || after.len() != expected.len()
        || after
            .iter()
            .zip(expected)
            .enumerate()
            .any(|(index, (new, old))| {
                new.text != old.text
                    || new.base_font != old.base_font
                    || new.font != old.font
                    || new.decodable != old.decodable
                    || new.color != old.color
                    || (new.size - old.size).abs() > 0.02
                    || if index == edited_line {
                        !compatible(new)
                            || !fits_source_rect(new.rect, old.rect)
                            || !clear_of_neighbors(new, index, &after)
                    } else {
                        !same_coordinates(new.rect, old.rect)
                    }
                    || !same_coordinates(new.baseline(), old.baseline())
            })
    {
        return Err("edited PDF changed source layout, fonts, or surrounding content".into());
    }
    Ok(())
}

fn displayed_rect(info: &PageInfo, rect: [f64; 4]) -> Option<[f64; 4]> {
    let [left, bottom, right, top] = rect;
    let [cl, cb, cr, ct] = info.crop.map(f64::from);
    if !matches!(info.rotation, 0 | 90 | 180 | 270)
        || ![cl, cb, cr, ct].into_iter().all(f64::is_finite)
        || cr - cl < 0.001
        || ct - cb < 0.001
        || left < cl
        || right > cr
        || bottom < cb
        || top > ct
    {
        return None;
    }
    let corners = [
        info.user_to_view_f64(left, bottom),
        info.user_to_view_f64(left, top),
        info.user_to_view_f64(right, bottom),
        info.user_to_view_f64(right, top),
    ];
    let ([x0, y0], [x1, y1]) = corners.into_iter().try_fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |([min_x, min_y], [max_x, max_y]), [x, y]| {
            (x.is_finite() && y.is_finite())
                .then(|| ([min_x.min(x), min_y.min(y)], [max_x.max(x), max_y.max(y)]))
        },
    )?;
    let (page_w, page_h) = (f64::from(info.width), f64::from(info.height));
    (page_w.is_finite()
        && page_h.is_finite()
        && x0 >= 0.0
        && y0 >= 0.0
        && x1 <= page_w
        && y1 <= page_h
        && x1 > x0
        && y1 > y0)
        .then_some([x0, y0, x1 - x0, y1 - y0])
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListArgs {
    page: usize,
    #[serde(default)]
    include_view_rects: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReplaceArgs {
    page: usize,
    line: usize,
    expected_revision: u64,
    expected_text: String,
    baseline: [f64; 2],
    text: String,
}

fn size_and_permission(doc: &Document) -> Result<(), EditorError> {
    if let Some(reason) = refusal(doc) {
        return Err(EditorError::Refused(reason.into()));
    }
    Ok(())
}

impl PdfEditor {
    pub(crate) fn list_content_text(&self, params: &Value) -> Result<Value, EditorError> {
        let ListArgs {
            page,
            include_view_rects,
        } = ListArgs::deserialize(params).map_err(command_error)?;
        let doc = self.document()?;
        size_and_permission(doc)?;
        let info = doc
            .info
            .pages
            .get(page)
            .ok_or_else(|| EditorError::Query("PDF page does not exist".into()))?;
        let inline = include_view_rects && doc.page_user_units().get(page) == Some(&1.0);
        let source = doc.text_lines(page);
        if source.len() > MAX_PAGE_ROWS {
            return Err(EditorError::Refused(
                "too many source lines on PDF page".into(),
            ));
        }
        let rows: Vec<_> = source
            .iter()
            .enumerate()
            .filter(|(line, row)| compatible(row) && clear_of_neighbors(row, *line, &source))
            .map(|(line, row)| {
                let mut listed = json!({
                    "line": line, "text": row.text, "baseline": row.baseline(), "rect": row.rect,
                });
                if let Some(rect) = inline.then(|| displayed_rect(info, row.rect)).flatten() {
                    listed["viewRect"] = json!(rect);
                }
                listed
            })
            .collect();
        Ok(json!({ "page": page, "revision": self.revision, "lines": rows }))
    }

    pub(crate) fn replace_content_text(&mut self, params: &Value) -> Result<Value, EditorError> {
        let input = ReplaceArgs::deserialize(params).map_err(command_error)?;
        if input.expected_revision != self.revision {
            return Err(EditorError::Refused(
                "the PDF revision changed; select the source line again".into(),
            ));
        }
        let live = self.document()?;
        size_and_permission(live)?;
        let source = SourceRow {
            page: input.page,
            line: input.line,
            text: &input.expected_text,
            baseline: input.baseline,
        };
        verify_replacement(Arc::clone(&live.bytes), source, &input.text)
            .map_err(EditorError::Refused)?;
        self.session
            .apply(
                self.doc,
                Edit::EditTextLine {
                    page: input.page,
                    line: input.line,
                    text: input.text,
                },
            )
            .map_err(command_error)?;
        Ok(json!({ "page": input.page, "line": input.line }))
    }
}

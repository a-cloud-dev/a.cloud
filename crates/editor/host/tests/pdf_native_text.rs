#![cfg(feature = "pdf")]

use acloud_editor::{Editor, PdfEditor};
use pdfcraft_engine::Session;
use serde_json::{Value, json};
use std::error::Error;
use std::sync::Arc;

fn fixture(font: &str, ops: &str) -> Vec<u8> {
    fixture_geometry(font, ops, "")
}

fn fixture_geometry(font: &str, ops: &str, geometry: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 220] {geometry} /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
        ),
        format!("<< /Length {} >>\nstream\n{ops}\nendstream", ops.len()),
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"),
    ];
    let mut pdf = String::from(if geometry.is_empty() {
        "%PDF-1.4\n"
    } else {
        "%PDF-1.7\n"
    });
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    ));
    pdf.into_bytes()
}

const LIST: &str = "contentText.lines";
const REPLACE: &str = "contentText.replaceLine";
type Check = Result<(), Box<dyn Error>>;

fn with_rows(font: &str, first: &str) -> Vec<u8> {
    fixture(
        font,
        &format!("BT /F1 14 Tf 30 157 Td ({first}) Tj 0 -29 Td (Do not touch.) Tj ET"),
    )
}

fn target(editor: &mut PdfEditor, old: &str, replacement: &str) -> Result<Value, Box<dyn Error>> {
    let source = editor.run(LIST, json!({ "page": 0 }))?;
    assert!(!source.changed);
    let rows = source.result["lines"]
        .as_array()
        .ok_or("no returned rows")?;
    let row = rows
        .iter()
        .find(|row| row["text"] == old)
        .ok_or("missing source row")?;
    assert!(row["rect"].as_array().is_some_and(|r| r.len() == 4));
    Ok(json!({
        "page": 0, "line": row["line"], "expectedRevision": source.result["revision"],
        "expectedText": row["text"], "baseline": row["baseline"], "text": replacement,
    }))
}

fn opened_rows(bytes: &[u8], font: &str, expected: &str, previous: &str) -> Check {
    let mut pdf = Session::new();
    pdf.set_javascript(false);
    let id = pdf.open_new("fixture.pdf", Arc::new(bytes.to_vec()))?;
    let doc = pdf.get(id).ok_or("PDF fixture not open")?;
    let lines = doc.text_lines(0);
    assert_eq!(lines.len(), 2);
    assert!(
        lines
            .iter()
            .any(|line| line.text == expected && line.base_font == font)
    );
    assert!(lines.iter().any(|line| line.text == "Do not touch."));
    assert!(lines.iter().all(|line| line.text != previous));
    assert!(doc.info.annotations.is_empty());
    Ok(())
}

fn persisted_fixture(font: &str, old: &str, replacement: &str, slug: &str) -> Check {
    let before = with_rows(font, old);
    let mut editor = PdfEditor::open("ordinary.pdf", &before)?;
    for id in [LIST, REPLACE] {
        let descriptor = editor
            .commands()
            .into_iter()
            .find(|command| command.id == id)
            .ok_or("missing descriptor")?;
        assert!(descriptor.enabled && descriptor.local_only);
        assert_eq!(descriptor.replayable, id == REPLACE);
        assert_eq!(descriptor.collab, "local");
    }
    let params = target(&mut editor, old, replacement)?;
    let revision = editor.revision();
    assert!(editor.run_remote(LIST, json!({"page": 0})).is_err());
    assert!(editor.run_remote(REPLACE, params.clone()).is_err());
    assert_eq!(editor.revision(), revision);
    let edited = editor.run(REPLACE, params.clone())?;
    assert!(edited.changed && edited.can_undo && edited.dirty);
    assert_eq!(edited.revision, revision + 1);
    let after = editor.save("pdf")?;
    opened_rows(&after, font, replacement, old)?;
    assert!(editor.run(REPLACE, params.clone()).is_err());
    assert_eq!(editor.revision(), edited.revision);

    editor.undo()?;
    opened_rows(&editor.save("pdf")?, font, old, replacement)?;
    assert!(
        editor.run(REPLACE, params).is_err(),
        "undo must not restore an old revision ticket"
    );
    editor.redo()?;
    opened_rows(&editor.save("pdf")?, font, replacement, old)?;

    if let Some(directory) = std::env::var_os("PDF_TEXT_PROOF_DIR") {
        let path = std::path::PathBuf::from(directory).join(slug);
        std::fs::create_dir_all(&path)?;
        std::fs::write(path.join("before.pdf"), before)?;
        std::fs::write(path.join("after.pdf"), after)?;
    }
    Ok(())
}

#[test]
fn courier_content_edit_is_local_revision_bound_undoable_and_saved() -> Check {
    persisted_fixture("Courier", "State: OPEN", "State: DONE", "courier")
}

#[test]
fn helvetica_number_content_edit_preserves_width_and_saves() -> Check {
    persisted_fixture("Helvetica", "Ref: 1234", "Ref: 5678", "helvetica")
}

#[test]
fn different_character_counts_fit_without_moving_neighboring_text() -> Check {
    persisted_fixture("Courier", "State: OPEN", "State: OK", "shorter-courier")?;
    persisted_fixture("Helvetica", "Ref: WWWW", "Ref: iiiii", "longer-helvetica")
}

#[test]
fn refuses_unsupported_fonts_forged_target_unsized_replacement_and_non_ascii() -> Check {
    let plain = with_rows("Courier", "State: OPEN");
    let mut editor = PdfEditor::open("plain.pdf", &plain)?;
    let mut widened = target(&mut editor, "State: OPEN", "State: LONGER")?;
    let revision = editor.revision();
    assert!(editor.run(REPLACE, widened.clone()).is_err());
    widened["text"] = json!("State: ÄÖ");
    assert!(editor.run(REPLACE, widened.clone()).is_err());
    widened["text"] = json!("State: DONE");
    widened["expectedText"] = json!("State: ABLE");
    assert!(editor.run(REPLACE, widened).is_err());
    let mut forged = target(&mut editor, "State: OPEN", "State: DONE")?;
    forged["baseline"][0] = json!(0);
    assert!(editor.run(REPLACE, forged).is_err());
    assert_eq!(editor.revision(), revision);
    opened_rows(
        &editor.save("pdf")?,
        "Courier",
        "State: OPEN",
        "State: DONE",
    )?;

    let mut unsupported = PdfEditor::open("serif.pdf", &with_rows("Times-Roman", "State: OPEN"))?;
    let query = unsupported.run(LIST, json!({ "page": 0 }))?;
    assert_eq!(query.result["lines"], json!([]));
    let mut proportion = PdfEditor::open("sans.pdf", &with_rows("Helvetica", "Ref: IIII"))?;
    let request = target(&mut proportion, "Ref: IIII", "Ref: WWWW")?;
    let revision = proportion.revision();
    assert!(proportion.run(REPLACE, request).is_err());
    assert_eq!(proportion.revision(), revision);
    opened_rows(
        &proportion.save("pdf")?,
        "Helvetica",
        "Ref: IIII",
        "Ref: WWWW",
    )?;
    Ok(())
}

fn rect(row: &Value, key: &str) -> Result<[f64; 4], Box<dyn Error>> {
    Ok(serde_json::from_value(row[key].clone())?)
}

#[test]
fn view_rect_is_opt_in_and_matches_real_raster_on_rotated_offset_crops() -> Check {
    for rotation in [0, 90, 180, 270] {
        let pdf = fixture_geometry(
            "Courier",
            "BT /F1 14 Tf 46 145 Td (Original row) Tj ET",
            &format!("/CropBox [20 35 270 200] /Rotate {rotation}"),
        );
        let mut editor = PdfEditor::open("cropped.pdf", &pdf)?;
        let source = editor.run(LIST, json!({"page": 0}))?;
        let inline = editor.run(LIST, json!({"page": 0, "includeViewRects": true}))?;
        let untouched = &source.result["lines"][0];
        let listed = &inline.result["lines"][0];
        assert!(!inline.changed);
        assert!(untouched.get("viewRect").is_none());
        for key in ["baseline", "rect", "text", "line"] {
            assert_eq!(untouched[key], listed[key]);
        }
        let [l, b, r, t] = rect(listed, "rect")?;
        let expected = match rotation {
            90 => [b - 35.0, l - 20.0, t - b, r - l],
            180 => [270.0 - r, b - 35.0, r - l, t - b],
            270 => [200.0 - t, 270.0 - r, t - b, r - l],
            _ => [l - 20.0, 200.0 - t, r - l, t - b],
        };
        let [x, y, w, h] = rect(listed, "viewRect")?;
        for (found, expected) in [x, y, w, h].into_iter().zip(expected) {
            assert!(
                (found - expected).abs() < 0.01,
                "rotation {rotation}: {found} != {expected}"
            );
        }
        let view = editor.view(&json!({}))?;
        let width = view["pages"][0]["w"].as_f64().ok_or("missing page width")?;
        let height = view["pages"][0]["h"]
            .as_f64()
            .ok_or("missing page height")?;
        assert!(x + w <= width && y + h <= height);
        let tile = editor
            .tile(&json!({"page": 0, "x": 0, "y": 0, "w": width, "h": height, "scale": 1}))?;
        let mut ink = 0;
        for (i, p) in tile.rgba.as_chunks::<4>().0.iter().enumerate() {
            if p[..3].iter().all(|v| *v < 64) {
                ink += 1;
                let xx = (i % tile.width as usize) as f64;
                let yy = (i / tile.width as usize) as f64;
                assert!(
                    xx >= x - 1.0 && xx <= x + w + 1.0 && yy >= y - 1.0 && yy <= y + h + 1.0,
                    "ink at {xx},{yy} outside inline rect: {x},{y},{w},{h}; rotation {rotation}"
                );
            }
        }
        assert!(ink > 20);
    }
    Ok(())
}

#[test]
fn nonstandard_user_unit_uses_original_list() -> Check {
    let pdf = fixture_geometry(
        "Courier",
        "BT /F1 14 Tf 46 145 Td (Original row) Tj ET",
        "/UserUnit 2",
    );
    let mut editor = PdfEditor::open("units.pdf", &pdf)?;
    let normal = editor.run(LIST, json!({"page": 0}))?;
    assert_eq!(normal.result["lines"][0]["text"], "Original row");
    let inline = editor.run(LIST, json!({"page": 0, "includeViewRects": true}))?;
    assert_eq!(normal.result, inline.result);
    Ok(())
}

#[test]
fn crop_clipped_source_is_not_an_inline_hit_target() -> Check {
    let pdf = fixture_geometry(
        "Courier",
        "BT /F1 14 Tf 250 145 Td (Crop crosses this row) Tj ET",
        "/CropBox [20 35 270 200]",
    );
    let mut editor = PdfEditor::open("clipped.pdf", &pdf)?;
    let normal = editor.run(LIST, json!({"page": 0}))?;
    assert_eq!(normal.result["lines"][0]["text"], "Crop crosses this row");
    assert!(rect(&normal.result["lines"][0], "rect")?[2] > 270.0);
    let inline = editor.run(LIST, json!({"page": 0, "includeViewRects": true}))?;
    assert_eq!(normal.result, inline.result);
    Ok(())
}

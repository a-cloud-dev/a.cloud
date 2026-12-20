use super::{Check, editor, failed};
use acloud_editor::{Editor, EditorError, PdfEditor};
use serde_json::{Value, json};

fn cropped_width(editor: &mut PdfEditor, page: usize) -> Result<f64, EditorError> {
    editor.view(&json!({}))?["pages"][page]["w"]
        .as_f64()
        .ok_or_else(|| failed("missing page width"))
}

fn asymmetric_margins() -> Value {
    json!({ "left": 36, "bottom": 10, "right": 24, "top": 18 })
}

fn mixed_units() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 500] /Resources <<>> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] /UserUnit 2 /Resources <<>> >>",
    ];
    let mut pdf = String::from("%PDF-1.6\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
    }
    let xref = pdf.len();
    pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    pdf.into_bytes()
}

#[test]
fn crop_selected_page_is_undoable_and_survives_real_pdf_save() -> Check {
    let mut e = editor()?;
    e.run("page.insertBlank", json!({"at": 1}))?;
    e.run("page.select", json!({"pages": [0]}))?;
    let first = cropped_width(&mut e, 0)?;
    let second = cropped_width(&mut e, 1)?;
    let result = e.run("page.crop", json!({"margins": asymmetric_margins()}))?;
    assert!(result.changed && result.dirty && result.can_undo);
    assert_eq!(cropped_width(&mut e, 0)?, first - 60.0);
    assert_eq!(cropped_width(&mut e, 1)?, second);
    e.undo()?;
    assert_eq!(cropped_width(&mut e, 0)?, first);
    e.redo()?;
    assert_eq!(cropped_width(&mut e, 0)?, first - 60.0);

    let saved = e.save("pdf")?;
    let mut reopened = PdfEditor::open("cropped.pdf", &saved)?;
    assert_eq!(cropped_width(&mut reopened, 0)?, first - 60.0);
    assert_eq!(cropped_width(&mut reopened, 1)?, second);
    reopened.run("page.resetCrop", json!({"pages": [0]}))?;
    let mut restored = PdfEditor::open("restored.pdf", &reopened.save("pdf")?)?;
    assert_eq!(cropped_width(&mut restored, 0)?, first);
    assert!(
        restored
            .run("find.search", json!({"query": "Quarterly report"}))?
            .result["found"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );
    Ok(())
}

#[test]
fn crop_points_respect_user_units_and_validate_all_pages_before_committing() -> Check {
    let mut editor = PdfEditor::open("mixed.pdf", &mixed_units())?;
    let first = cropped_width(&mut editor, 0)?;
    let second = cropped_width(&mut editor, 1)?;
    assert_eq!((first, second), (300.0, 200.0));
    for args in [
        json!({"pages": [0, "1"], "margins": asymmetric_margins()}),
        json!({"pages": [0, 4_294_967_296_u64], "margins": asymmetric_margins()}),
        json!({"pages": [], "margins": asymmetric_margins()}),
        json!({"pages": [0, 1], "margins": {"left": -1, "bottom": 0, "right": 0, "top": 0}}),
        json!({"pages": [0, 1], "margins": {"left": 220, "bottom": 0, "right": 0, "top": 0}}),
    ] {
        assert!(editor.run("page.crop", args).is_err());
        assert_eq!(cropped_width(&mut editor, 0)?, first);
        assert_eq!(cropped_width(&mut editor, 1)?, second);
    }
    editor.run(
        "page.crop",
        json!({"pages": [0, 1], "margins": asymmetric_margins()}),
    )?;
    assert_eq!(cropped_width(&mut editor, 0)?, first - 60.0);
    assert_eq!(cropped_width(&mut editor, 1)?, second - 60.0);
    editor.undo()?;
    assert_eq!(cropped_width(&mut editor, 0)?, first);
    assert_eq!(cropped_width(&mut editor, 1)?, second);
    Ok(())
}

#[test]
fn crop_geometry_view_is_opt_in_and_reports_original_physical_media_and_insets() -> Check {
    let mut editor = PdfEditor::open("mixed.pdf", &mixed_units())?;
    editor.run(
        "page.crop",
        json!({"pages": [1], "margins": asymmetric_margins()}),
    )?;
    assert!(editor.view(&json!({}))?["pages"][1]["mediaW"].is_null());
    let pages = editor.view(&json!({"includeCropGeometry": true}))?["pages"].clone();
    assert_eq!(pages[1]["mediaW"], 200.0);
    assert_eq!(pages[1]["mediaH"], 400.0);
    assert_eq!(
        pages[1]["cropInsets"],
        json!({
            "left": 36.0, "bottom": 10.0, "right": 24.0, "top": 18.0,
        })
    );
    assert_eq!(pages[0]["cropInsets"]["left"], 0.0);
    Ok(())
}

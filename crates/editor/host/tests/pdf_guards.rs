#![cfg(feature = "pdf")]

#[path = "pdf/guarded.rs"]
mod guarded;

use acloud_editor::{Editor, PdfEditor};
use guarded::{Check, padded, protected, rows, scans, signed, text_line};
use pdfcraft_engine::{Changes, Protection};
use serde_json::{Value, json};
use std::error::Error;

const LINES: &str = "contentText.lines";
const REPLACE: &str = "contentText.replaceLine";
const PLAN: &str = "ocr.scanPlan";
const RASTER: &str = "ocr.scanRaster";
const COPY: &str = "ocr.searchableCopy";
const CROP: &str = "page.crop";
const RESET: &str = "page.resetCrop";

const TEXT_REFUSED: &str = "native text editing is unavailable for this PDF";
const TEXT_TOO_LARGE: &str = "PDF exceeds the native text edit limit";
const OCR_REFUSED: &str = "OCR requires a small, unprotected PDF";
const OCR_BUDGET: &str = "PDF scan exceeds the OCR page or pixel budget";
const OCR_PAGE_SIZE: &str = "Scan page size or rotation is not supported";
const CROP_SIGNED: &str = "cropping is unavailable for signed PDFs";
const CROP_LOCKED: &str = "the document does not allow page changes";
const MIB: usize = 1024 * 1024;

fn params(id: &str) -> Value {
    match id {
        LINES => json!({ "page": 0 }),
        REPLACE => json!({
            "page": 0, "line": 0, "expectedRevision": 1, "expectedText": "State: OPEN",
            "baseline": [30.0, 157.0], "text": "State: DONE",
        }),
        COPY => json!({ "revision": 1, "pages": [] }),
        CROP => json!({
            "pages": [0], "margins": { "left": 5, "bottom": 5, "right": 5, "top": 5 },
        }),
        RESET => json!({ "pages": [0] }),
        _ => json!({}),
    }
}

fn disabled_reason(editor: &PdfEditor, id: &str) -> Result<Option<String>, Box<dyn Error>> {
    let command = editor
        .commands()
        .into_iter()
        .find(|command| command.id == id)
        .ok_or("missing descriptor")?;
    assert_eq!(command.enabled, command.disabled_reason.is_none());
    Ok(command.disabled_reason)
}

fn offers(bytes: &[u8], ids: &[&str]) -> Check {
    let editor = PdfEditor::open("allowed.pdf", bytes)?;
    for id in ids {
        assert_eq!(disabled_reason(&editor, id)?, None, "{id}");
    }
    Ok(())
}

fn refuses(bytes: &[u8], ids: &[&str], reason: &str) -> Check {
    let mut editor = PdfEditor::open("guarded.pdf", bytes)?;
    let before = editor.save("pdf")?;
    let revision = editor.revision();
    for id in ids {
        assert_eq!(disabled_reason(&editor, id)?.as_deref(), Some(reason));
        let error = editor.run(id, params(id)).err().ok_or("command ran")?;
        assert!(error.to_string().contains(reason), "{id}: {error}");
    }
    assert_eq!(editor.revision(), revision);
    assert_eq!(editor.save("pdf")?, before);
    Ok(())
}

fn restrictions() -> [Protection; 2] {
    let locked = Protection {
        permissions_password: Some("owner".into()),
        ..Protection::default()
    };
    let generous = Protection {
        changes: Changes::AnyExceptExtract,
        copy: true,
        ..locked.clone()
    };
    [locked, generous]
}

#[test]
fn signed_pdfs_refuse_text_edits_recognition_and_crop() -> Check {
    let text = text_line("State: OPEN");
    offers(&text, &[LINES, REPLACE, CROP, RESET])?;
    refuses(&signed(&text)?, &[LINES, REPLACE], TEXT_REFUSED)?;
    refuses(&signed(&text)?, &[CROP, RESET], CROP_SIGNED)?;
    let scan = scans(1, 200);
    offers(&scan, &[PLAN, RASTER, COPY])?;
    refuses(&signed(&scan)?, &[PLAN, RASTER, COPY], OCR_REFUSED)
}

#[test]
fn encrypted_pdfs_refuse_text_edits_recognition_and_crop() -> Check {
    for protection in restrictions() {
        let text = protected(&text_line("State: OPEN"), protection.clone())?;
        refuses(&text, &[LINES, REPLACE], TEXT_REFUSED)?;
        refuses(&text, &[CROP, RESET], CROP_LOCKED)?;
        let scan = protected(&scans(1, 200), protection)?;
        refuses(&scan, &[PLAN, RASTER, COPY], OCR_REFUSED)?;
    }
    let locked = Protection {
        open_password: Some("reader".into()),
        ..Protection::default()
    };
    let unreadable = protected(&text_line("State: OPEN"), locked)?;
    assert!(PdfEditor::open("password.pdf", &unreadable).is_err());
    Ok(())
}

#[test]
fn text_edit_limits_hold_for_file_size_line_length_and_line_count() -> Check {
    let text = text_line("State: OPEN");
    offers(&padded(&text, 8 * MIB - 4096), &[LINES, REPLACE])?;
    refuses(&padded(&text, 8 * MIB), &[LINES, REPLACE], TEXT_TOO_LARGE)?;

    for (length, listed) in [(160, 1), (161, 0)] {
        let mut editor = PdfEditor::open("long.pdf", &text_line(&"i".repeat(length)))?;
        let found = editor.run(LINES, params(LINES))?;
        assert_eq!(found.result["lines"].as_array().map(Vec::len), Some(listed));
    }

    let mut full = PdfEditor::open("full.pdf", &rows(2000))?;
    let found = full.run(LINES, params(LINES))?;
    assert_eq!(found.result["lines"].as_array().map(Vec::len), Some(2000));
    let mut crowded = PdfEditor::open("crowded.pdf", &rows(2001))?;
    let error = crowded.run(LINES, params(LINES)).err().ok_or("listed")?;
    assert!(error.to_string().contains("too many source lines"));
    Ok(())
}

#[test]
fn recognition_limits_hold_for_file_size_pages_and_pixels() -> Check {
    let all = [PLAN, RASTER, COPY];
    let small = scans(1, 200);
    offers(&padded(&small, 8 * MIB - 4096), &all)?;
    refuses(&padded(&small, 8 * MIB), &all, OCR_REFUSED)?;

    offers(&scans(12, 200), &all)?;
    refuses(&scans(13, 200), &all, OCR_BUDGET)?;
    refuses(&scans(25, 200), &all, OCR_REFUSED)?;

    offers(&scans(4, 1150), &all)?;
    refuses(&scans(5, 1150), &all, OCR_BUDGET)?;
    refuses(&scans(1, 1160), &all, OCR_PAGE_SIZE)
}

#[test]
fn recognition_refuses_oversized_words_and_word_lists() -> Check {
    let mut editor = PdfEditor::open("scan.pdf", &scans(1, 200))?;
    let raster = editor.run(RASTER, json!({}))?.result;
    let mut copy = |text: &str, count: usize| {
        let word = json!({ "text": text, "bbox": [20, 30, 95, 60] });
        editor.run(
            COPY,
            json!({
                "revision": raster["revision"], "width": raster["width"],
                "height": raster["height"], "words": vec![word; count],
            }),
        )
    };
    assert!(copy(&"a".repeat(128), 1).is_ok());
    for (length, count, reason) in [
        (129, 1, "Invalid OCR word"),
        (1, 2001, "Invalid OCR page or word count"),
        (1, 0, "Invalid OCR page or word count"),
    ] {
        let error = copy(&"a".repeat(length), count).err().ok_or("accepted")?;
        assert!(error.to_string().contains(reason), "{error}");
    }
    Ok(())
}

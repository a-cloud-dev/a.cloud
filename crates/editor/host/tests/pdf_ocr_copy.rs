#![cfg(feature = "pdf")]

use acloud_editor::{Editor, PdfEditor};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use pdfcraft_engine::{
    Session,
    export::{Exporter, encode_png},
};
use serde_json::json;
use std::{error::Error, sync::Arc};

#[test]
fn ocr_commands_create_separate_searchable_copy() -> Result<(), Box<dyn Error>> {
    let source = Session::new()
        .create_from_images(&[("scan.png".into(), encode_png(100, 100, &[230; 40_000])?)])?;
    let mut pdf = PdfEditor::open("scan.pdf", source.as_slice())?;
    let before = pdf.save("pdf")?;
    let scan = pdf.run("ocr.scanRaster", json!({}))?;
    assert!(!scan.changed);
    let params = json!({
        "revision": scan.result["revision"], "width": scan.result["width"], "height": scan.result["height"],
        "words": [{ "text": "Grüße", "bbox": [20,30,95,60] }, { "text": "Straße", "bbox": [105,30,180,60] }]
    });
    let outcome = pdf.run("ocr.searchableCopy", params.clone())?;
    assert!(!outcome.changed);
    assert_eq!(outcome.dirty, scan.dirty);
    assert_eq!(outcome.can_undo, scan.can_undo);
    assert_eq!(outcome.revision, scan.revision);
    assert_eq!(pdf.save("pdf")?, before);
    assert!(
        pdf.run_remote("ocr.searchableCopy", params.clone())
            .is_err()
    );
    let mut bad = params.clone();
    bad["words"][0]["bbox"] = json!([-20, 30, 95, 60]);
    assert!(pdf.run("ocr.searchableCopy", bad).is_err());
    let mut stale = params;
    stale["revision"] = json!(999);
    assert!(pdf.run("ocr.searchableCopy", stale).is_err());
    let bytes = STANDARD.decode(outcome.result["bytes"].as_str().ok_or("missing copy")?)?;
    let mut searchable = PdfEditor::open("copy.pdf", &bytes)?;
    assert!(searchable.run("ocr.scanRaster", json!({})).is_err());
    let mut check = Session::new();
    let original = check.open_new("original.pdf", source)?;
    let copy = check.open_new("copy.pdf", Arc::new(bytes))?;
    let original = check.get(original).ok_or("missing original")?;
    let copy = check.get(copy).ok_or("missing copy")?;
    assert!(original.text_lines(0).is_empty());
    let text = copy
        .text_lines(0)
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(text, "Grüße Straße");
    assert_eq!(
        Exporter::new(original).png(0, 144.0)?,
        Exporter::new(copy).png(0, 144.0)?
    );
    Ok(())
}

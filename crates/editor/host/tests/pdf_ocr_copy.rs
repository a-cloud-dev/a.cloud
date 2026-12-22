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

#[test]
fn multi_page_ocr_keeps_source_and_pixels_and_rejects_bad_page_tickets()
-> Result<(), Box<dyn Error>> {
    let source = Session::new().create_from_images(&[
        ("first.png".into(), encode_png(100, 100, &[230; 40_000])?),
        ("second.png".into(), encode_png(100, 100, &[190; 40_000])?),
    ])?;
    let mut pdf = PdfEditor::open("two.pdf", source.as_slice())?;
    let before = pdf.save("pdf")?;
    let plan = pdf.run("ocr.scanPlan", json!({}))?;
    assert_eq!(plan.result["pages"], json!([0, 1]));
    assert!(!plan.changed);
    let revision = plan.result["revision"].clone();
    assert!(pdf.run_remote("ocr.scanPlan", json!({})).is_err());
    assert!(
        pdf.run("ocr.scanRaster", json!({ "page": 2, "revision": revision }))
            .is_err()
    );
    assert!(
        pdf.run("ocr.scanRaster", json!({ "page": 1, "revision": 999 }))
            .is_err()
    );
    let pages = scan_pages(&mut pdf, &revision)?;
    reject_bad_page_tickets(&mut pdf, &revision, &pages);

    let result = pdf.run(
        "ocr.searchableCopy",
        json!({ "revision": revision, "pages": pages }),
    )?;
    assert!(!result.changed);
    assert_eq!(result.revision, plan.revision);
    assert_eq!(result.result["pages"], 2);
    assert_eq!(result.result["words"], 4);
    assert_eq!(pdf.save("pdf")?, before);
    let saved = STANDARD.decode(result.result["bytes"].as_str().ok_or("missing copy")?)?;
    copy_keeps_pixels_and_gains_text(source, saved)
}

fn copy_keeps_pixels_and_gains_text(
    source: Arc<Vec<u8>>,
    saved: Vec<u8>,
) -> Result<(), Box<dyn Error>> {
    let mut verify = Session::new();
    let original = verify.open_new("source.pdf", source)?;
    let copy = verify.open_new("copy.pdf", Arc::new(saved))?;
    let original = verify.get(original).ok_or("source")?;
    let copy = verify.get(copy).ok_or("copy")?;
    assert_eq!(copy.info.pages.len(), 2);
    for (index, expected) in ["Seite Eins", "Page Two"].into_iter().enumerate() {
        assert!(original.text_lines(index).is_empty());
        let text = copy
            .text_lines(index)
            .into_iter()
            .map(|row| row.text)
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(text, expected);
        assert_eq!(
            Exporter::new(original).png(index, 144.0)?,
            Exporter::new(copy).png(index, 144.0)?
        );
    }
    Ok(())
}

fn reject_bad_page_tickets(
    pdf: &mut PdfEditor,
    revision: &serde_json::Value,
    pages: &[serde_json::Value],
) {
    let duplicate = json!({ "revision": revision, "pages": [pages[0], pages[0]] });
    assert!(pdf.run("ocr.searchableCopy", duplicate).is_err());
    let mut wrong_size = pages.to_vec();
    wrong_size[1]["width"] = json!(1);
    assert!(
        pdf.run(
            "ocr.searchableCopy",
            json!({ "revision": revision, "pages": wrong_size })
        )
        .is_err()
    );
}

fn scan_pages(
    pdf: &mut PdfEditor,
    revision: &serde_json::Value,
) -> Result<Vec<serde_json::Value>, Box<dyn Error>> {
    let mut pages = Vec::new();
    for (page, text) in ["Seite Eins", "Page Two"].into_iter().enumerate() {
        let raster = pdf.run(
            "ocr.scanRaster",
            json!({ "page": page, "revision": revision }),
        )?;
        assert_eq!(raster.result["page"], page);
        assert!(!raster.changed);
        let words: Vec<_> = text
            .split_whitespace()
            .enumerate()
            .map(|(index, text)| {
                let x = 20 + index * 100;
                json!({ "text": text, "bbox": [x, 30, x + 55, 60] })
            })
            .collect();
        pages.push(json!({ "page": page, "width": raster.result["width"], "height": raster.result["height"], "words": words }));
    }
    Ok(pages)
}

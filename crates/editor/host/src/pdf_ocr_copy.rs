use base64::{Engine as _, engine::general_purpose::STANDARD};
use pdfcraft_engine::{
    Document, Session,
    export::Exporter,
    ocr::{OcrPage, PlacedWord, Word},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::{EditorError, pdf::PdfEditor};

pub(crate) const RASTER: &str = "ocr.scanRaster";
pub(crate) const COPY: &str = "ocr.searchableCopy";
const DPI: f64 = 216.0;
const MAX_INPUT: usize = 8 * 1024 * 1024;
const MAX_PIXELS: u64 = 12_000_000;

fn refuse(message: impl Into<String>) -> EditorError {
    EditorError::Refused(message.into())
}

pub(crate) fn refusal(doc: &Document) -> Option<&'static str> {
    if doc.info.encrypted
        || doc.permissions().is_some()
        || !doc.allows_copying()
        || !doc.allows_modification()
        || doc.is_signed()
        || !doc.signatures.is_empty()
        || !doc.repair_log().is_empty()
        || doc.info.xfa.is_some()
        || !doc.form.is_empty()
        || !doc.info.annotations.is_empty()
        || doc.bytes.len() > MAX_INPUT
        || doc.info.pages.len() != 1
    {
        return Some("OCR requires a small, unprotected one-page scan");
    }
    let page = &doc.info.pages[0];
    let pixels =
        (f64::from(page.width) * DPI / 72.0).ceil() * (f64::from(page.height) * DPI / 72.0).ceil();
    if page.width <= 0.0
        || page.height <= 0.0
        || !pixels.is_finite()
        || pixels > MAX_PIXELS as f64
        || page.rotation != 0
    {
        return Some("Scan page size or rotation is not supported");
    }
    if !doc.text_lines(0).is_empty() || doc.page_images(0).is_empty() {
        return Some("OCR requires an image-only scan without an existing text layer");
    }
    None
}

fn raster(doc: &Document) -> Result<(Vec<u8>, u32, u32), EditorError> {
    let png = Exporter::new(doc).png(0, DPI).map_err(refuse)?;
    let dim = |offset| {
        let bytes: [u8; 4] = png.get(offset..offset + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    };
    let (Some(width), Some(height)) = (dim(16), dim(20)) else {
        return Err(refuse("Invalid scan raster"));
    };
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(refuse("Invalid scan raster dimensions"));
    }
    Ok((png, width, height))
}

#[derive(Deserialize)]
struct BoxWord {
    text: String,
    bbox: [f32; 4],
}

#[derive(Deserialize)]
struct Recognized {
    revision: u64,
    width: u32,
    height: u32,
    words: Vec<BoxWord>,
}

fn place_words(
    words: Vec<BoxWord>,
    width: u32,
    height: u32,
    info: &pdfcraft_render::PageInfo,
) -> Result<Vec<PlacedWord>, EditorError> {
    let mut placed = Vec::with_capacity(words.len());
    for word in words {
        let [x0, y0, x1, y1] = word.bbox;
        if !(x0 >= 0.0
            && y0 >= 0.0
            && x0 < x1
            && y0 < y1
            && x1 <= width as f32
            && y1 <= height as f32)
            || word.text.is_empty()
            || word.text.len() > 128
            || word
                .text
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(refuse("Invalid OCR word"));
        }
        placed.push(PlacedWord::place(
            &Word::new(word.text, word.bbox, "tesseract-wasm"),
            |x, y| {
                info.view_to_user_f64(
                    f64::from(x) / f64::from(width) * f64::from(info.width),
                    f64::from(y) / f64::from(height) * f64::from(info.height),
                )
            },
        ));
    }
    Ok(placed)
}

impl PdfEditor {
    pub(crate) fn ocr_scan_raster(&self) -> Result<Value, EditorError> {
        let doc = self.document()?;
        if let Some(reason) = refusal(doc) {
            return Err(refuse(reason));
        }
        let (png, width, height) = raster(doc)?;
        Ok(
            json!({ "png": STANDARD.encode(png), "width": width, "height": height,
            "revision": self.revision }),
        )
    }

    pub(crate) fn ocr_searchable_copy(&self, params: &Value) -> Result<Value, EditorError> {
        let data: Recognized =
            serde_json::from_value(params.clone()).map_err(|_| refuse("Invalid OCR result"))?;
        if data.revision != self.revision || data.words.is_empty() || data.words.len() > 2000 {
            return Err(refuse("OCR result is stale, empty or too large"));
        }
        let source = self.document()?;
        if let Some(reason) = refusal(source) {
            return Err(refuse(reason));
        }
        let (_, width, height) = raster(source)?;
        if data.width != width || data.height != height {
            return Err(refuse("OCR result does not match the scan raster"));
        }
        let mut copy = Session::new();
        copy.set_javascript(false);
        let id = copy
            .open_new("searchable-copy.pdf", Arc::clone(&source.bytes))
            .map_err(|e| refuse(e.to_string()))?;
        let info = &source.info.pages[0];
        let placed = place_words(data.words, width, height, info)?;
        let guard = copy
            .ocr_guard(id)
            .ok_or_else(|| refuse("OCR copy is unavailable"))?;
        let found = OcrPage {
            page: 0,
            words: placed,
            already_on_page: 0,
            skipped: None,
            notes: vec![],
        };
        let count = copy
            .apply_ocr_checked(id, &[found], &guard)
            .map_err(refuse)?;
        let bytes = copy.save_bytes(id).map_err(|e| refuse(e.to_string()))?;
        copy.check_save(id, &bytes)
            .map_err(|e| refuse(e.to_string()))?;
        if bytes.len() > MAX_INPUT {
            return Err(refuse("Searchable copy exceeds the size limit"));
        }
        Ok(json!({ "bytes": STANDARD.encode(bytes.as_slice()), "words": count }))
    }
}

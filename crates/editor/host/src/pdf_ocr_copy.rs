use base64::{Engine as _, engine::general_purpose::STANDARD};
use pdfcraft_engine::{
    Document, Session,
    export::Exporter,
    ocr::{OcrPage, PlacedWord, Word},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc};

use crate::{EditorError, pdf::PdfEditor};

pub(crate) const PLAN: &str = "ocr.scanPlan";
pub(crate) const RASTER: &str = "ocr.scanRaster";
pub(crate) const COPY: &str = "ocr.searchableCopy";
const DPI: f64 = 216.0;
const MAX_INPUT: usize = 8 * 1024 * 1024;
const MAX_PIXELS: u64 = 12_000_000;
const MAX_TOTAL_PIXELS: u64 = 48_000_000;
const MAX_PAGES: usize = 24;
const MAX_SCANS: usize = 12;
const MAX_WORDS: usize = 2000;

fn refuse(message: impl Into<String>) -> EditorError {
    EditorError::Refused(message.into())
}

fn scanned_pages(doc: &Document) -> Result<Vec<usize>, &'static str> {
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
        || doc.info.pages.len() > MAX_PAGES
    {
        return Err("OCR requires a small, unprotected PDF");
    }
    let mut scans = Vec::new();
    let mut total_pixels = 0u64;
    for (index, page) in doc.info.pages.iter().enumerate() {
        if !doc.text_lines(index).is_empty() || doc.page_images(index).is_empty() {
            continue;
        }
        let pixels = (f64::from(page.width) * DPI / 72.0).ceil()
            * (f64::from(page.height) * DPI / 72.0).ceil();
        if page.width <= 0.0
            || page.height <= 0.0
            || !pixels.is_finite()
            || pixels > MAX_PIXELS as f64
            || page.rotation != 0
        {
            return Err("Scan page size or rotation is not supported");
        }
        total_pixels += pixels as u64;
        if total_pixels > MAX_TOTAL_PIXELS || scans.len() == MAX_SCANS {
            return Err("PDF scan exceeds the OCR page or pixel budget");
        }
        scans.push(index);
    }
    if scans.is_empty() {
        return Err("OCR requires an image-only scan without an existing text layer");
    }
    Ok(scans)
}

pub(crate) fn refusal(doc: &Document) -> Option<&'static str> {
    scanned_pages(doc).err()
}

fn raster(doc: &Document, page: usize) -> Result<(Vec<u8>, u32, u32), EditorError> {
    let png = Exporter::new(doc).png(page, DPI).map_err(refuse)?;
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
#[serde(deny_unknown_fields)]
struct RasterRequest {
    page: Option<usize>,
    revision: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecognizedPage {
    page: usize,
    width: u32,
    height: u32,
    words: Vec<BoxWord>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Recognized {
    Multi {
        revision: u64,
        pages: Vec<RecognizedPage>,
    },
    Single {
        revision: u64,
        width: u32,
        height: u32,
        words: Vec<BoxWord>,
    },
}

fn checked_pages(
    source: &Document,
    scans: &[usize],
    pages: Vec<RecognizedPage>,
) -> Result<Vec<OcrPage>, EditorError> {
    if pages.is_empty() || pages.len() > scans.len() {
        return Err(refuse("Invalid OCR page count"));
    }
    let mut seen = BTreeSet::new();
    let mut placed = Vec::with_capacity(pages.len());
    for candidate in pages {
        let page = candidate.page;
        if !scans.contains(&page)
            || !seen.insert(page)
            || candidate.words.is_empty()
            || candidate.words.len() > MAX_WORDS
        {
            return Err(refuse("Invalid OCR page or word count"));
        }
        let (_, width, height) = raster(source, page)?;
        if candidate.width != width || candidate.height != height {
            return Err(refuse("OCR result does not match the scan raster"));
        }
        placed.push(OcrPage {
            page,
            words: place_words(candidate.words, width, height, &source.info.pages[page])?,
            already_on_page: 0,
            skipped: None,
            notes: vec![],
        });
    }
    placed.sort_by_key(|page| page.page);
    Ok(placed)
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
    pub(crate) fn ocr_scan_plan(&self) -> Result<Value, EditorError> {
        let doc = self.document()?;
        let scans = scanned_pages(doc).map_err(refuse)?;
        Ok(json!({ "pages": scans, "revision": self.revision }))
    }

    pub(crate) fn ocr_scan_raster(&self, params: &Value) -> Result<Value, EditorError> {
        let args: RasterRequest =
            serde_json::from_value(params.clone()).map_err(|_| refuse("Invalid OCR request"))?;
        let doc = self.document()?;
        let scans = scanned_pages(doc).map_err(refuse)?;
        let page = match (args.page, args.revision) {
            (Some(page), Some(revision)) if revision == self.revision && scans.contains(&page) => {
                page
            }
            (None, None) if doc.info.pages.len() == 1 => 0,
            _ => return Err(refuse("OCR page request is stale or ineligible")),
        };
        let (png, width, height) = raster(doc, page)?;
        Ok(
            json!({ "png": STANDARD.encode(png), "page": page, "width": width,
            "height": height, "revision": self.revision }),
        )
    }

    pub(crate) fn ocr_searchable_copy(&self, params: &Value) -> Result<Value, EditorError> {
        let data: Recognized =
            serde_json::from_value(params.clone()).map_err(|_| refuse("Invalid OCR result"))?;
        let source = self.document()?;
        let scans = scanned_pages(source).map_err(refuse)?;
        let pages = match data {
            Recognized::Multi { revision, pages } if revision == self.revision => pages,
            Recognized::Single {
                revision,
                width,
                height,
                words,
            } if revision == self.revision && source.info.pages.len() == 1 => {
                vec![RecognizedPage {
                    page: 0,
                    width,
                    height,
                    words,
                }]
            }
            _ => return Err(refuse("OCR result is stale")),
        };
        let found = checked_pages(source, &scans, pages)?;
        let page_count = found.len();
        let mut copy = Session::new();
        copy.set_javascript(false);
        let id = copy
            .open_new("searchable-copy.pdf", Arc::clone(&source.bytes))
            .map_err(|e| refuse(e.to_string()))?;
        let guard = copy
            .ocr_guard(id)
            .ok_or_else(|| refuse("OCR copy is unavailable"))?;
        let count = copy.apply_ocr_checked(id, &found, &guard).map_err(refuse)?;
        let bytes = copy.save_bytes(id).map_err(|e| refuse(e.to_string()))?;
        copy.check_save(id, &bytes)
            .map_err(|e| refuse(e.to_string()))?;
        if bytes.len() > MAX_INPUT {
            return Err(refuse("Searchable copy exceeds the size limit"));
        }
        Ok(
            json!({ "bytes": STANDARD.encode(bytes.as_slice()), "words": count, "pages": page_count }),
        )
    }
}

use crate::EditorError;
use crate::host::Raster;
use crate::pdf::PdfEditor;
use crate::pdf_text::{Hit, Search, Selection};
use pdfcraft_engine::Document;
use pdfcraft_render::{PageRenderer, PageText, RenderRequest, RequestKind, Tile};
use serde_json::{Value, json};
use std::sync::Arc;

const MAX_TILE_SIDE: f64 = 4000.0;
const MAX_SEARCH_HITS: usize = 2000;

fn number(query: &Value, key: &str) -> f64 {
    query[key].as_f64().unwrap_or(0.0)
}

fn rects_json(page: usize, rects: &[[f32; 4]]) -> Vec<Value> {
    rects
        .iter()
        .map(|r| json!({ "page": page, "x": r[0], "y": r[1], "w": r[2] - r[0], "h": r[3] - r[1] }))
        .collect()
}

fn pages_json(doc: &Document, include_crop_geometry: bool) -> Vec<Value> {
    let geometry = include_crop_geometry.then(|| (doc.page_boxes(), doc.page_user_units()));
    let mut pages: Vec<Value> = doc
        .info
        .pages
        .iter()
        .enumerate()
        .map(|(i, p)| json!({ "w": p.width, "h": p.height, "number": i + 1, "rotation": p.rotation, "label": p.label }))
        .collect();
    if let Some((boxes, units)) = geometry {
        for ((page, boxes), unit) in pages.iter_mut().zip(boxes).zip(units) {
            let [x0, y0, x1, y1] = boxes[0];
            let [left, bottom, right, top] = boxes[1];
            let w = (x1 - x0) * unit;
            let h = (y1 - y0) * unit;
            let insets =
                [left - x0, bottom - y0, x1 - right, y1 - top].map(|inset| inset.max(0.0) * unit);
            if w.is_finite()
                && w > 0.0
                && h.is_finite()
                && h > 0.0
                && insets.iter().all(|n| n.is_finite())
            {
                page["mediaW"] = json!(w);
                page["mediaH"] = json!(h);
                page["cropInsets"] = json!({
                    "left": insets[0], "bottom": insets[1],
                    "right": insets[2], "top": insets[3],
                });
            }
        }
    }
    pages
}

impl PdfEditor {
    fn renderer(&self) -> Result<PageRenderer, EditorError> {
        let doc = self.document()?;
        let config = self.session.render_config(self.doc).unwrap_or_default();
        Ok(PageRenderer::new(doc.display.clone(), config))
    }

    pub(crate) fn page_text(&mut self, page: usize) -> Result<Arc<PageText>, EditorError> {
        if let Some(known) = self.text.page(page) {
            return Ok(known);
        }
        if page >= self.page_count() {
            return Err(EditorError::Query(format!("page {page} does not exist")));
        }
        let request = RenderRequest {
            page,
            kind: RequestKind::Text,
            scale: 1.0,
            ..RenderRequest::default()
        };
        let rendered = self.renderer()?.render(request);
        let text = rendered.text.ok_or_else(|| {
            EditorError::Query(rendered.error.unwrap_or_else(|| "no text layer".into()))
        })?;
        self.text.remember(page, text.clone());
        Ok(text)
    }

    pub(crate) fn select_range(&mut self, params: &Value) -> Result<(), EditorError> {
        let page = params["page"].as_u64().unwrap_or(0) as usize;
        let text = self.page_text(page)?;
        let (x0, y0) = (number(params, "x0") as f32, number(params, "y0") as f32);
        let (x1, y1) = (number(params, "x1") as f32, number(params, "y1") as f32);
        let ends = text.nearest(x0, y0).zip(text.nearest(x1, y1));
        self.text.selection = ends.map(|(a, b)| {
            let range = a.min(b)..a.max(b) + 1;
            Selection {
                page,
                rects: text.line_rects(range.clone()),
                text: text.text_of(range.clone()),
                range,
            }
        });
        Ok(())
    }

    pub(crate) fn select_word(&mut self, params: &Value) -> Result<(), EditorError> {
        let page = params["page"].as_u64().unwrap_or(0) as usize;
        let text = self.page_text(page)?;
        let at = text.nearest(number(params, "x") as f32, number(params, "y") as f32);
        self.text.selection = at.and_then(|i| text.word_at(i)).map(|(a, b)| {
            let range = a..b + 1;
            Selection {
                page,
                rects: text.line_rects(range.clone()),
                text: text.text_of(range.clone()),
                range,
            }
        });
        Ok(())
    }

    pub(crate) fn search(&mut self, params: &Value) -> Result<usize, EditorError> {
        let query = params["query"].as_str().unwrap_or_default().to_string();
        let (case, whole) = (
            params["caseSensitive"].as_bool().unwrap_or(false),
            params["wholeWords"].as_bool().unwrap_or(false),
        );
        let mut hits = Vec::new();
        if !query.is_empty() {
            for page in 0..self.page_count() {
                let text = self.page_text(page)?;
                for range in text.find_opts_limited(&query, case, whole, MAX_SEARCH_HITS) {
                    hits.push(Hit {
                        page,
                        rects: text.line_rects(range),
                    });
                }
                if hits.len() >= MAX_SEARCH_HITS {
                    break;
                }
            }
        }
        let found = hits.len();
        self.text.search = Some(Search {
            query,
            hits,
            current: 0,
        });
        Ok(found)
    }

    pub(crate) fn step_search(&mut self, forward: bool) {
        if let Some(search) = self.text.search.as_mut().filter(|s| !s.hits.is_empty()) {
            let count = search.hits.len();
            search.current = if forward {
                (search.current + 1) % count
            } else {
                (search.current + count - 1) % count
            };
        }
    }

    pub(crate) fn view_info(&mut self, query: &Value) -> Result<Value, EditorError> {
        let doc = self.document()?;
        let pages = pages_json(doc, query["includeCropGeometry"].as_bool() == Some(true));
        let selection = self
            .text
            .selection
            .as_ref()
            .map(|s| rects_json(s.page, &s.rects))
            .unwrap_or_default();
        let search = self.text.search.as_ref();
        let matches: Vec<Value> = search
            .map(|s| {
                s.hits
                    .iter()
                    .enumerate()
                    .flat_map(|(i, h)| {
                        rects_json(h.page, &h.rects).into_iter().map(move |mut r| {
                            r["current"] = json!(i == s.current);
                            r
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let current = search.and_then(|s| s.hits.get(s.current)).map(|h| h.page);
        Ok(json!({
            "revision": self.revision,
            "pages": pages,
            "caret": null,
            "selection": selection,
            "layoutMs": 0,
            "matches": matches,
            "matchCount": search.map_or(0, |s| s.hits.len()),
            "matchIndex": search.map_or(0, |s| s.current),
            "matchPage": current,
            "selectedText": self.text.selected_text(),
            "selectedPages": self.pages,
            "fields": self.fields_json()?,
            "annotations": self.annotations_json()?,
            "redactionMarks": self.document()?.redaction_marks(),
        }))
    }

    pub(crate) fn render_tile(&mut self, query: &Value) -> Result<Raster, EditorError> {
        let page = query["page"].as_u64().unwrap_or(0) as usize;
        let scale = number(query, "scale").clamp(0.25, 4.0);
        let size = self
            .document()?
            .info
            .pages
            .get(page)
            .map(|p| (f64::from(p.width), f64::from(p.height)))
            .ok_or_else(|| EditorError::Query(format!("page {page} does not exist")))?;
        let full = (
            (size.0 * scale).ceil().max(1.0),
            (size.1 * scale).ceil().max(1.0),
        );
        let x = (number(query, "x") * scale)
            .floor()
            .clamp(0.0, full.0 - 1.0);
        let y = (number(query, "y") * scale)
            .floor()
            .clamp(0.0, full.1 - 1.0);
        let w = (number(query, "w") * scale)
            .ceil()
            .clamp(1.0, (full.0 - x).min(MAX_TILE_SIDE * scale));
        let h = (number(query, "h") * scale)
            .ceil()
            .clamp(1.0, (full.1 - y).min(MAX_TILE_SIDE * scale));
        let request = RenderRequest {
            page,
            kind: RequestKind::Pixels,
            tile: Some(Tile {
                x: x as u32,
                y: y as u32,
                w: w as u32,
                h: h as u32,
            }),
            scale: scale as f32,
            ..RenderRequest::default()
        };
        let rendered = self.renderer()?.render(request);
        if let Some(error) = rendered.error {
            return Err(EditorError::Query(error));
        }
        Ok(Raster {
            width: rendered.width,
            height: rendered.height,
            rgba: rendered.rgba.to_vec(),
        })
    }
}

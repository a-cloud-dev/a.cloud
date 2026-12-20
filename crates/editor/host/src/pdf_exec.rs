use crate::EditorError;
use crate::pdf::{PdfEditor, command_error};
use pdfcraft_engine::LineEnding;
use pdfcraft_engine::{Edit, Markup, NewAnnotation, NoteIcon, OverlayLook, Shape, Style};
use serde_json::{Value, json};

fn page_of(params: &Value) -> usize {
    params["page"].as_u64().unwrap_or(0) as usize
}

fn pair(value: &Value) -> Option<[f64; 2]> {
    Some([value.get(0)?.as_f64()?, value.get(1)?.as_f64()?])
}

fn rect4(value: &Value) -> Option<[f64; 4]> {
    let at = |i: usize| value.get(i).and_then(Value::as_f64);
    Some([at(0)?, at(1)?, at(2)?, at(3)?])
}

fn color(value: &Value, fallback: [f64; 3]) -> [f64; 3] {
    let at = |i: usize| {
        value
            .get(i)
            .and_then(Value::as_f64)
            .map(|v| v.clamp(0.0, 1.0))
    };
    match (at(0), at(1), at(2)) {
        (Some(r), Some(g), Some(b)) => [r, g, b],
        _ => fallback,
    }
}

fn style(params: &Value, fallback: [f64; 3], width: f64) -> Style {
    Style {
        color: color(&params["color"], fallback),
        opacity: params["opacity"].as_f64().unwrap_or(1.0).clamp(0.05, 1.0),
        width: params["width"].as_f64().unwrap_or(width).clamp(0.0, 40.0),
        fill: params
            .get("fill")
            .filter(|f| f.is_array())
            .map(|f| color(f, [1.0, 1.0, 1.0])),
        ..Style::default()
    }
}

fn indices(params: &Value) -> Vec<usize> {
    params["pages"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_u64)
                .map(|p| p as usize)
                .collect()
        })
        .unwrap_or_default()
}

impl PdfEditor {
    fn author(&self, params: &Value) -> String {
        params["author"]
            .as_str()
            .map_or_else(|| self.me.clone(), str::to_string)
    }

    fn apply(&mut self, edit: Edit) -> Result<(), EditorError> {
        self.session.apply(self.doc, edit).map_err(command_error)
    }

    fn annotate(
        &mut self,
        params: &Value,
        shape: Shape,
        style: Style,
        contents: String,
    ) -> Result<Value, EditorError> {
        let author = self.author(params);
        let page = page_of(params);
        self.apply(Edit::AddAnnotation(NewAnnotation {
            page,
            shape,
            style,
            contents,
            author,
        }))?;
        self.remember_id(params, page)?;
        Ok(json!({ "page": page }))
    }

    fn remember_id(&mut self, params: &Value, page: usize) -> Result<(), EditorError> {
        let Some(id) = params["@id"].as_str() else {
            return Ok(());
        };
        let known: Vec<&String> = self.ids.values().collect();
        let newest = self
            .document()?
            .info
            .annotations
            .iter()
            .filter(|a| a.page == page && a.parent.is_none() && a.subtype != "Popup")
            .filter_map(|a| a.name.clone().map(|name| (a.index, name)))
            .filter(|(_, name)| !known.contains(&name))
            .max_by_key(|(index, _)| *index);
        if let Some((_, name)) = newest {
            self.ids.insert(id.to_string(), name);
        }
        Ok(())
    }

    fn located(&self, params: &Value) -> Result<(usize, usize), EditorError> {
        let Some(id) = params["@ref"].as_str() else {
            let index = params["index"].as_u64().unwrap_or(0) as usize;
            return Ok((page_of(params), index));
        };
        let names = [self.ids.get(id).cloned(), Some(crate::pdf_ids::uuid_of(id))];
        self.document()?
            .info
            .annotations
            .iter()
            .find(|a| {
                a.name
                    .as_ref()
                    .is_some_and(|n| names.iter().flatten().any(|m| m == n))
            })
            .map(|a| (a.page, a.index))
            .ok_or_else(|| EditorError::Command(format!("no comment with id {id}")))
    }

    fn quads_of(&mut self, params: &Value) -> Result<(usize, Vec<[f64; 8]>), EditorError> {
        let (page, rects) = match (params["quads"].as_array(), &self.text.selection) {
            (Some(quads), _) => (
                page_of(params),
                quads
                    .iter()
                    .filter_map(|q| {
                        rect4(q).map(|r| [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32])
                    })
                    .collect(),
            ),
            (None, Some(selection)) => (selection.page, selection.rects.clone()),
            _ => return Err(EditorError::Command("nothing is selected".into())),
        };
        let info = self
            .document()?
            .info
            .pages
            .get(page)
            .cloned()
            .ok_or_else(|| EditorError::Command(format!("page {page} does not exist")))?;
        let quads = rects
            .iter()
            .map(|r| {
                let a = info.view_to_user_f64(f64::from(r[0]), f64::from(r[1]));
                let b = info.view_to_user_f64(f64::from(r[2]), f64::from(r[1]));
                let c = info.view_to_user_f64(f64::from(r[0]), f64::from(r[3]));
                let d = info.view_to_user_f64(f64::from(r[2]), f64::from(r[3]));
                [a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]]
            })
            .collect();
        Ok((page, quads))
    }

    fn user_rect(&self, page: usize, rect: [f64; 4]) -> Result<[f64; 4], EditorError> {
        let info = self
            .document()?
            .info
            .pages
            .get(page)
            .ok_or_else(|| EditorError::Command(format!("page {page} does not exist")))?;
        let a = info.view_to_user_f64(rect[0], rect[1]);
        let b = info.view_to_user_f64(rect[2], rect[3]);
        Ok([
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[0].max(b[0]),
            a[1].max(b[1]),
        ])
    }

    fn user_point(&self, page: usize, at: [f64; 2]) -> Result<[f64; 2], EditorError> {
        let info = self
            .document()?
            .info
            .pages
            .get(page)
            .ok_or_else(|| EditorError::Command(format!("page {page} does not exist")))?;
        Ok(info.view_to_user_f64(at[0], at[1]))
    }

    fn markup(&mut self, kind: Markup, params: &Value) -> Result<Value, EditorError> {
        let (page, quads) = self.quads_of(params)?;
        let fallback = if matches!(kind, Markup::Highlight) {
            [1.0, 0.82, 0.0]
        } else {
            [0.85, 0.1, 0.1]
        };
        let mut next = params.clone();
        next["page"] = json!(page);
        self.annotate(
            &next,
            Shape::TextMarkup { kind, quads },
            style(params, fallback, 1.0),
            String::new(),
        )
    }

    fn view_rect(&self, params: &Value, key: &str) -> Result<[f64; 4], EditorError> {
        let rect = rect4(&params[key])
            .ok_or_else(|| EditorError::Command(format!("`{key}` must be [x0, y0, x1, y1]")))?;
        self.user_rect(page_of(params), rect)
    }

    fn shape(&mut self, params: &Value, oval: bool) -> Result<Value, EditorError> {
        let rect = self.view_rect(params, "rect")?;
        let shape = if oval {
            Shape::Oval { rect }
        } else {
            Shape::Rectangle { rect }
        };
        self.annotate(
            params,
            shape,
            style(params, [0.85, 0.1, 0.1], 2.0),
            String::new(),
        )
    }

    fn line(&mut self, params: &Value) -> Result<Value, EditorError> {
        let page = page_of(params);
        let ends = pair(&params["from"])
            .zip(pair(&params["to"]))
            .ok_or_else(|| EditorError::Command("`from` and `to` must be [x, y]".into()))?;
        let (from, to) = (
            self.user_point(page, ends.0)?,
            self.user_point(page, ends.1)?,
        );
        let end = if params["arrow"].as_bool().unwrap_or(false) {
            LineEnding::OpenArrow
        } else {
            LineEnding::None
        };
        self.annotate(
            params,
            Shape::Line {
                from,
                to,
                start: LineEnding::None,
                end,
            },
            style(params, [0.85, 0.1, 0.1], 2.0),
            String::new(),
        )
    }

    fn ink(&mut self, params: &Value) -> Result<Value, EditorError> {
        let page = page_of(params);
        let mut strokes = Vec::new();
        for stroke in params["strokes"].as_array().into_iter().flatten() {
            let points = stroke.as_array().into_iter().flatten().filter_map(pair);
            strokes.push(
                points
                    .map(|p| self.user_point(page, p))
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        self.annotate(
            params,
            Shape::Ink { strokes },
            style(params, [0.1, 0.3, 0.85], 2.0),
            String::new(),
        )
    }

    fn note(&mut self, params: &Value) -> Result<Value, EditorError> {
        let at = pair(&json!([params["x"], params["y"]]))
            .ok_or_else(|| EditorError::Command("`x` and `y` are required".into()))?;
        let at = self.user_point(page_of(params), at)?;
        let text = params["text"].as_str().unwrap_or_default().to_string();
        self.annotate(
            params,
            Shape::Note {
                at,
                icon: NoteIcon::Comment,
            },
            style(params, [1.0, 0.82, 0.0], 1.0),
            text,
        )
    }

    fn free_text(&mut self, params: &Value) -> Result<Value, EditorError> {
        let rect = self.view_rect(params, "rect")?;
        let font_size = params["fontSize"]
            .as_f64()
            .unwrap_or(12.0)
            .clamp(4.0, 144.0);
        let text = params["text"].as_str().unwrap_or_default().to_string();
        self.annotate(
            params,
            Shape::TextBox { rect, font_size },
            style(params, [0.0, 0.0, 0.0], 0.0),
            text,
        )
    }

    fn mark_redaction(&mut self, params: &Value) -> Result<Value, EditorError> {
        let (page, quads) = match params["rect"].as_array() {
            Some(_) => {
                let r = self.view_rect(params, "rect")?;
                (
                    page_of(params),
                    vec![[r[0], r[3], r[2], r[3], r[0], r[1], r[2], r[1]]],
                )
            }
            None => self.quads_of(params)?,
        };
        let overlay = params["overlay"].as_str().unwrap_or_default().to_string();
        let mut next = params.clone();
        next["page"] = json!(page);
        self.annotate(
            &next,
            Shape::Redact {
                quads,
                overlay,
                look: OverlayLook::default(),
            },
            style(params, [1.0, 0.0, 0.0], 1.0),
            String::new(),
        )
    }

    pub(crate) fn execute_edit(&mut self, id: &str, params: &Value) -> Result<Value, EditorError> {
        match id {
            crate::pdf_content_text::LIST => self.list_content_text(params),
            crate::pdf_ocr_copy::PLAN => self.ocr_scan_plan(),
            crate::pdf_ocr_copy::RASTER => self.ocr_scan_raster(params),
            crate::pdf_ocr_copy::COPY => self.ocr_searchable_copy(params),
            crate::pdf_content_text::REPLACE => self.replace_content_text(params),
            "annot.highlight" => self.markup(Markup::Highlight, params),
            "annot.underline" => self.markup(Markup::Underline, params),
            "annot.strikeout" => self.markup(Markup::StrikeOut, params),
            "annot.note" => self.note(params),
            "annot.freetext" => self.free_text(params),
            "annot.ink" => self.ink(params),
            "annot.rectangle" => self.shape(params, false),
            "annot.oval" => self.shape(params, true),
            "annot.line" => self.line(params),
            "annot.delete" => {
                let (page, index) = self.located(params)?;
                self.apply(Edit::DeleteAnnotation { page, index })
                    .map(|()| Value::Null)
            }
            "annot.contents" => {
                let (page, index) = self.located(params)?;
                let text = params["text"].as_str().unwrap_or_default().to_string();
                self.apply(Edit::SetAnnotationContents { page, index, text })
                    .map(|()| Value::Null)
            }
            "redact.mark" => self.mark_redaction(params),
            "redact.apply" => self
                .apply(Edit::ApplyRedactions {
                    pages: params["pages"].as_array().map(|_| indices(params)),
                })
                .map(|()| Value::Null),
            "redact.clear" => self.apply(Edit::ClearRedactions).map(|()| Value::Null),
            _ => self.execute_page_or_form(id, params),
        }
    }
}

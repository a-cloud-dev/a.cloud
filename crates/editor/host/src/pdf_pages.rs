use crate::EditorError;
use crate::pdf::{PdfEditor, command_error};
use crate::pdf_commands::crop_refusal;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use pdfcraft_engine::{BoxSpec, Edit, FieldValue, FormFieldKind, PageBox};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const DEFAULT_WIDTH: f64 = 595.0;
const DEFAULT_HEIGHT: f64 = 842.0;

fn pages_of(params: &Value) -> Vec<usize> {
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

fn crop_pages(params: &Value, count: usize) -> Result<Vec<usize>, EditorError> {
    let bad = || EditorError::Command("Select valid page indices to crop.".into());
    let pages = params["pages"].as_array().ok_or_else(bad)?;
    if pages.is_empty() || pages.len() > count {
        return Err(bad());
    }
    let indices: BTreeSet<_> = pages
        .iter()
        .map(|page| {
            page.as_u64()
                .and_then(|index| usize::try_from(index).ok())
                .filter(|index| *index < count)
                .ok_or_else(bad)
        })
        .collect::<Result<_, _>>()?;
    Ok(indices.into_iter().collect())
}

fn physical_margins(params: &Value) -> Result<[f64; 4], EditorError> {
    let mut margins = [0.0; 4];
    for (margin, edge) in margins.iter_mut().zip(["left", "bottom", "right", "top"]) {
        *margin = params["margins"][edge]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .ok_or_else(|| {
                EditorError::Command(format!("Supply a non-negative crop margin for {edge}."))
            })?;
    }
    Ok(margins)
}

fn field_value(value: &Value) -> FieldValue {
    match value {
        Value::Bool(on) => FieldValue::Check(*on),
        Value::Array(items) => FieldValue::Choice(
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
        ),
        Value::Null => FieldValue::Text(String::new()),
        other => FieldValue::Text(
            other
                .as_str()
                .map_or_else(|| other.to_string(), str::to_string),
        ),
    }
}

fn kind_name(kind: FormFieldKind) -> &'static str {
    match kind {
        FormFieldKind::Text => "text",
        FormFieldKind::CheckBox => "checkbox",
        FormFieldKind::Radio => "radio",
        FormFieldKind::PushButton => "button",
        FormFieldKind::Combo => "combo",
        FormFieldKind::List => "list",
        FormFieldKind::Signature => "signature",
    }
}

impl PdfEditor {
    pub(crate) fn execute(&mut self, id: &str, params: &Value) -> Result<Value, EditorError> {
        match id {
            "edit.undo" | "edit.redo" => self.history(id == "edit.undo"),
            "select.text" => self.select_range(params).map(|()| Value::Null),
            "select.word" => self.select_word(params).map(|()| Value::Null),
            "select.clear" => {
                self.text.selection = None;
                Ok(Value::Null)
            }
            "edit.copy" => Ok(json!({ "text": self.text.selected_text() })),
            "find.search" => self.search(params).map(|found| json!({ "found": found })),
            "find.next" | "find.previous" => {
                self.step_search(id == "find.next");
                Ok(Value::Null)
            }
            "find.clear" => {
                self.text.search = None;
                Ok(Value::Null)
            }
            "page.select" => {
                let count = self.page_count();
                self.pages = pages_of(params)
                    .into_iter()
                    .filter(|p| *p < count)
                    .collect();
                Ok(Value::Null)
            }
            "page.extract" => self.extract(params),
            _ => self.execute_edit(id, params),
        }
    }

    fn history(&mut self, undo: bool) -> Result<Value, EditorError> {
        let label = if undo {
            self.session.undo(self.doc)
        } else {
            self.session.redo(self.doc)
        };
        let label = label.map_err(command_error)?;
        self.revision += 1;
        self.text.forget_pages();
        Ok(json!({ "label": format!("{label:?}") }))
    }

    fn extract(&mut self, params: &Value) -> Result<Value, EditorError> {
        let bytes = self
            .session
            .extract(self.doc, &pages_of(params))
            .map_err(command_error)?;
        Ok(json!({ "bytes": STANDARD.encode(bytes.as_slice()) }))
    }

    pub(crate) fn execute_page_or_form(
        &mut self,
        id: &str,
        params: &Value,
    ) -> Result<Value, EditorError> {
        let edit = match id {
            "page.rotate" => Edit::RotatePages {
                pages: pages_of(params),
                degrees: params["degrees"].as_i64().unwrap_or(90),
            },
            "page.delete" => Edit::DeletePages {
                pages: pages_of(params),
            },
            "page.move" => Edit::MovePages {
                pages: pages_of(params),
                to: params["to"].as_u64().unwrap_or(0) as usize,
            },
            "page.insertBlank" => Edit::InsertBlankPage {
                at: params["at"].as_u64().unwrap_or(0) as usize,
                width: params["width"].as_f64().unwrap_or(DEFAULT_WIDTH),
                height: params["height"].as_f64().unwrap_or(DEFAULT_HEIGHT),
            },
            "page.insertFrom" => self.insert_from(params)?,
            "page.crop" | "page.resetCrop" => self.crop_edit(id, params)?,
            "form.fill" => Edit::SetFieldValue {
                name: params["name"].as_str().unwrap_or_default().to_string(),
                value: field_value(&params["value"]),
            },
            "form.reset" => Edit::ResetForm {
                names: params["names"].as_array().map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                }),
            },
            other => {
                return Err(EditorError::Refused(format!(
                    "`{other}` is not a pdf command"
                )));
            }
        };
        self.session.apply(self.doc, edit).map_err(command_error)?;
        Ok(Value::Null)
    }

    fn crop_edit(&self, id: &str, params: &Value) -> Result<Edit, EditorError> {
        let doc = self.document()?;
        if let Some(reason) = crop_refusal(doc) {
            return Err(EditorError::Refused(reason.into()));
        }
        let pages = crop_pages(params, doc.info.pages.len())?;
        if id == "page.resetCrop" {
            return Ok(Edit::SetPageBox {
                pages,
                which: PageBox::Crop,
                spec: BoxSpec::Remove,
            });
        }
        let margins = physical_margins(params)?;
        let units = doc.page_user_units();
        let mut by_unit = BTreeMap::<u64, Vec<usize>>::new();
        for page in pages {
            let unit = units
                .get(page)
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(|| {
                    EditorError::Command("PDF page dimensions could not be read.".into())
                })?;
            by_unit.entry(unit.to_bits()).or_default().push(page);
        }
        let mut edits: Vec<_> = by_unit
            .into_iter()
            .map(|(unit, pages)| Edit::SetPageBox {
                pages,
                which: PageBox::Crop,
                spec: BoxSpec::Margins(margins.map(|value| value / f64::from_bits(unit))),
            })
            .collect();
        if edits.len() == 1
            && let Some(edit) = edits.pop()
        {
            return Ok(edit);
        }
        Ok(Edit::Batch {
            label: "Crop pages".into(),
            edits,
        })
    }

    fn insert_from(&self, params: &Value) -> Result<Edit, EditorError> {
        let encoded = params["bytes"]
            .as_str()
            .ok_or_else(|| EditorError::Command("`bytes` (base64) is required".into()))?;
        let bytes = STANDARD.decode(encoded).map_err(command_error)?;
        Ok(Edit::InsertPagesFrom {
            name: params["name"]
                .as_str()
                .unwrap_or("inserted.pdf")
                .to_string(),
            bytes: Arc::new(bytes),
            pages: params["pages"].as_array().map(|_| pages_of(params)),
            at: params["at"].as_u64().unwrap_or(0) as usize,
            field_conflicts: pdfcraft_engine::FieldConflicts::default(),
        })
    }

    pub(crate) fn fields_json(&self) -> Result<Value, EditorError> {
        let doc = self.document()?;
        let fields: Vec<Value> = doc
            .form
            .iter()
            .map(|f| {
                let widgets: Vec<Value> = f
                    .widgets
                    .iter()
                    .filter_map(|w| {
                        let page = w.page?;
                        let info = doc.info.pages.get(page)?;
                        let a = info.user_to_view_f64(w.rect[0], w.rect[1]);
                        let b = info.user_to_view_f64(w.rect[2], w.rect[3]);
                        Some(json!({
                            "page": page,
                            "x": a[0].min(b[0]), "y": a[1].min(b[1]),
                            "w": (a[0] - b[0]).abs(), "h": (a[1] - b[1]).abs(),
                            "on": w.on_state,
                        }))
                    })
                    .collect();
                json!({
                    "name": f.name,
                    "kind": kind_name(f.kind),
                    "value": f.value,
                    "options": f.options,
                    "multiline": f.has(pdfcraft_engine::field_flags::MULTILINE),
                    "readOnly": f.has(pdfcraft_engine::field_flags::READ_ONLY),
                    "maxLen": f.max_len,
                    "tooltip": f.tooltip,
                    "widgets": widgets,
                })
            })
            .collect();
        Ok(Value::Array(fields))
    }

    pub(crate) fn annotations_json(&self) -> Result<Value, EditorError> {
        let doc = self.document()?;
        let items: Vec<Value> = doc
            .info
            .annotations
            .iter()
            .filter(|a| {
                !matches!(a.subtype.as_str(), "Widget" | "Link" | "Popup") && a.parent.is_none()
            })
            .filter_map(|a| {
                let info = doc.info.pages.get(a.page)?;
                let p = info.user_to_view_f64(f64::from(a.rect[0]), f64::from(a.rect[1]));
                let q = info.user_to_view_f64(f64::from(a.rect[2]), f64::from(a.rect[3]));
                Some(json!({
                    "page": a.page, "index": a.index, "subtype": a.subtype,
                    "id": a.name.as_ref().map(|n| self.ids.iter().find(|(_, v)| *v == n).map_or_else(|| n.clone(), |(k, _)| k.clone())),
                    "author": a.author, "contents": a.contents,
                    "x": p[0].min(q[0]), "y": p[1].min(q[1]),
                    "w": (p[0] - q[0]).abs(), "h": (p[1] - q[1]).abs(),
                }))
            })
            .collect();
        Ok(Value::Array(items))
    }
}

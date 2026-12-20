use crate::host::{CommandDescriptor, Editor, Outcome, Raster};
use crate::pdf_commands::{descriptor, find};
use crate::pdf_text::TextState;
use crate::{EditorError, refusal};
use pdfcraft_engine::{DocId, Session};
use serde_json::{Value, json};
use std::cell::Cell;
use std::sync::Arc;

const MAX_OPEN_BYTES: usize = 96 * 1024 * 1024;

thread_local! {
    static OP_TIME: Cell<i64> = const { Cell::new(0) };
}

fn op_time() -> i64 {
    OP_TIME.with(Cell::get)
}

pub struct PdfEditor {
    pub(crate) session: Session,
    pub(crate) doc: DocId,
    pub(crate) name: String,
    pub(crate) revision: u64,
    pub(crate) me: String,
    pub(crate) text: TextState,
    pub(crate) pages: Vec<usize>,
    pub(crate) ids: std::collections::BTreeMap<String, String>,
}

pub(crate) fn command_error(e: impl std::fmt::Display) -> EditorError {
    EditorError::Command(e.to_string())
}

impl PdfEditor {
    pub fn open(name: &str, bytes: &[u8]) -> Result<Self, EditorError> {
        if bytes.len() > MAX_OPEN_BYTES {
            return Err(EditorError::Open(format!(
                "the file is {} bytes, over the {MAX_OPEN_BYTES} byte limit",
                bytes.len()
            )));
        }
        let mut session = Session::new().with_clock(op_time);
        let doc = session
            .open_new(name, Arc::new(bytes.to_vec()))
            .map_err(|e| EditorError::Open(e.to_string()))?;
        Ok(Self {
            session,
            doc,
            name: name.to_string(),
            revision: 1,
            me: String::new(),
            text: TextState::default(),
            pages: vec![0],
            ids: std::collections::BTreeMap::new(),
        })
    }

    pub(crate) fn document(&self) -> Result<&pdfcraft_engine::Document, EditorError> {
        self.session
            .get(self.doc)
            .ok_or_else(|| EditorError::Query("the document is closed".into()))
    }

    pub(crate) fn page_count(&self) -> usize {
        self.document().map_or(0, |d| d.info.pages.len())
    }

    pub(crate) fn run_checked(&mut self, id: &str, params: Value) -> Result<Outcome, EditorError> {
        if let Some(r) = refusal(id, &params) {
            return Err(EditorError::Refused(r.0));
        }
        let spec =
            find(id).ok_or_else(|| EditorError::Refused(format!("`{id}` is not a pdf command")))?;
        let before = self.document()?.edit_generation();
        let selection = self.text.signature();
        OP_TIME.with(|t| t.set(params["time"].as_i64().unwrap_or(0)));
        let params = self.with_defaults(id, params);
        let result = self.execute(id, &params)?;
        let changed = self.document()?.edit_generation() != before && spec.edits;
        if changed {
            self.revision += 1;
            self.text.forget_pages();
            let count = self.page_count();
            self.pages.retain(|p| *p < count);
            if self.pages.is_empty() {
                self.pages.push(0);
            }
        }
        Ok(self.outcome(
            result,
            changed,
            selection != self.text.signature(),
            spec.edits,
        ))
    }

    pub(crate) fn with_defaults(&self, id: &str, mut params: Value) -> Value {
        let on_pages = id.starts_with("page.")
            && !matches!(id, "page.select" | "page.insertBlank" | "page.insertFrom");
        if let Value::Object(fields) = &mut params {
            if on_pages && !fields.contains_key("pages") {
                fields.insert("pages".into(), json!(self.pages));
            }
            if matches!(id, "page.insertBlank" | "page.insertFrom") && !fields.contains_key("at") {
                let after = self.pages.iter().max().map_or(0, |p| p + 1);
                fields.insert("at".into(), json!(after));
            }
        }
        params
    }

    fn outcome(
        &self,
        result: Value,
        changed: bool,
        selection_changed: bool,
        edits: bool,
    ) -> Outcome {
        let doc = self.document().ok();
        Outcome {
            result,
            revision: self.revision,
            changed,
            selection_changed,
            dirty: doc.is_some_and(|d| d.dirty),
            can_undo: doc.is_some_and(|d| d.can_undo().is_some()),
            can_redo: doc.is_some_and(|d| d.can_redo().is_some()),
            dirty_from_page: (changed && edits).then_some(0),
        }
    }
}

impl Editor for PdfEditor {
    fn kind(&self) -> &'static str {
        "pdf"
    }

    fn run(&mut self, id: &str, params: Value) -> Result<Outcome, EditorError> {
        self.run_checked(id, params)
    }

    fn commands(&self) -> Vec<CommandDescriptor> {
        let doc = self.document().ok();
        crate::pdf_commands::all()
            .iter()
            .map(|spec| descriptor(spec, doc, &self.text))
            .collect()
    }

    fn view(&mut self, query: &Value) -> Result<Value, EditorError> {
        self.view_info(query)
    }

    fn tile(&mut self, query: &Value) -> Result<Raster, EditorError> {
        self.render_tile(query)
    }

    fn state(&self) -> Value {
        let doc = self.document().ok();
        json!({
            "kind": "pdf", "title": self.name, "revision": self.revision,
            "dirty": doc.is_some_and(|d| d.dirty),
            "canUndo": doc.is_some_and(|d| d.can_undo().is_some()),
            "canRedo": doc.is_some_and(|d| d.can_redo().is_some()),
            "undoDepth": doc.map_or(0, pdfcraft_engine::Document::undo_depth),
            "words": 0, "selectedText": self.text.selected_text(),
            "pages": self.page_count(),
        })
    }

    fn save(&mut self, _format: &str) -> Result<Vec<u8>, EditorError> {
        let bytes = self
            .session
            .save_bytes(self.doc)
            .map_err(|e| EditorError::Save(e.to_string()))?;
        Ok(crate::pdf_ids::renamed(bytes.as_ref(), &self.ids))
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn run_remote(&mut self, id: &str, params: Value) -> Result<Outcome, EditorError> {
        if crate::pdf_content_text::is_local_command(id)
            || matches!(
                id,
                crate::pdf_ocr_copy::PLAN | crate::pdf_ocr_copy::RASTER | crate::pdf_ocr_copy::COPY
            )
        {
            return Err(EditorError::Refused(
                "native PDF content commands are local only".into(),
            ));
        }
        let mut outcome = self.run_checked(id, params)?;
        outcome.can_undo = false;
        outcome.can_redo = false;
        Ok(outcome)
    }

    fn set_per_run_history(&mut self, _on: bool) {}

    fn set_author(&mut self, author: &str) {
        self.me = author.to_string();
    }

    fn apply_committed(&mut self, op: &crate::CommittedOp) -> Result<Outcome, EditorError> {
        let mut params = op.params.clone();
        if let Value::Object(fields) = &mut params {
            let shown = if op.name.is_empty() {
                &op.author
            } else {
                &op.name
            };
            fields.insert("author".into(), Value::String(shown.clone()));
        }
        self.run_remote(&op.command, params)
    }

    fn undo(&mut self) -> Result<Outcome, EditorError> {
        self.run_checked("edit.undo", json!({}))
    }

    fn redo(&mut self) -> Result<Outcome, EditorError> {
        self.run_checked("edit.redo", json!({}))
    }
}

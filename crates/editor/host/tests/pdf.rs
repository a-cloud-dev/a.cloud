#![cfg(feature = "pdf")]

#[path = "pdf/crop.rs"]
mod crop;

use acloud_editor::{Editor, EditorError, PdfEditor};
use pdfcraft_engine::{Edit, NewField, Session};
use serde_json::{Value, json};
use std::sync::Arc;

type Check = Result<(), EditorError>;

const BODY: &str = "Quarterly report\nAlpha beta gamma delta\nSecret 4711 stays inside\nOmega";

fn failed(e: impl std::fmt::Display) -> EditorError {
    EditorError::Open(e.to_string())
}

fn generated(title: &str, body: &str) -> Result<Vec<u8>, EditorError> {
    let session = Session::new();
    let bytes = session.create_from_text(title, body).map_err(failed)?;
    Ok(bytes.as_ref().clone())
}

fn with_form() -> Result<Vec<u8>, EditorError> {
    let mut session = Session::new();
    let id = session
        .open_new("form.pdf", Arc::new(generated("Application", BODY)?))
        .map_err(failed)?;
    let fields = [
        (
            "name",
            NewField::Text { multiline: false },
            [72.0, 600.0, 300.0, 624.0],
        ),
        ("agree", NewField::CheckBox, [72.0, 560.0, 90.0, 578.0]),
    ];
    for (name, kind, rect) in fields {
        session
            .apply(
                id,
                Edit::AddField {
                    page: 0,
                    rect,
                    kind,
                    name: Some(name.into()),
                },
            )
            .map_err(failed)?;
    }
    Ok(session.save_bytes(id).map_err(failed)?.as_ref().clone())
}

fn editor() -> Result<PdfEditor, EditorError> {
    PdfEditor::open("report.pdf", &generated("Quarterly", BODY)?)
}

fn find_first(e: &mut PdfEditor, query: &str) -> Result<Value, EditorError> {
    e.run("find.search", json!({"query": query}))?;
    let view = e.view(&json!({}))?;
    Ok(view["matches"][0].clone())
}

fn select_word(e: &mut PdfEditor, word: &str) -> Check {
    let hit = find_first(e, word)?;
    let (x, y, h) = (
        hit["x"].as_f64().unwrap_or(0.0),
        hit["y"].as_f64().unwrap_or(0.0),
        hit["h"].as_f64().unwrap_or(1.0),
    );
    e.run(
        "select.word",
        json!({"page": 0, "x": x + 1.0, "y": y + h / 2.0}),
    )?;
    Ok(())
}

#[test]
fn a_generated_pdf_opens_with_pages_commands_and_state() -> Check {
    let mut e = editor()?;
    let view = e.view(&json!({}))?;
    assert_eq!(view["pages"].as_array().map(Vec::len), Some(1));
    assert!(view["pages"][0]["w"].as_f64().unwrap_or(0.0) > 100.0);
    assert_eq!(e.state()["kind"], "pdf");
    assert_eq!(e.state()["pages"], 1);
    assert!(e.commands().iter().any(|c| c.id == "annot.highlight"));
    Ok(())
}

#[test]
fn a_tile_has_ink_on_a_white_page() -> Check {
    let mut e = editor()?;
    let tile = e.tile(&json!({"page": 0, "x": 0, "y": 0, "w": 300, "h": 200, "scale": 1}))?;
    assert_eq!((tile.width, tile.height), (300, 200));
    let dark = tile.rgba.chunks(4).filter(|p| p[0] < 100).count();
    let white = tile.rgba.chunks(4).filter(|p| p[0] > 250).count();
    assert!(dark > 20 && white > 1000, "dark {dark} white {white}");
    Ok(())
}

#[test]
fn search_finds_text_steps_and_clears() -> Check {
    let mut e = editor()?;
    let found = e.run("find.search", json!({"query": "a"}))?;
    assert!(found.result["found"].as_u64().unwrap_or(0) > 3);
    let first = e.view(&json!({}))?["matchIndex"].clone();
    e.run("find.next", json!({}))?;
    assert_ne!(e.view(&json!({}))?["matchIndex"], first);
    e.run("find.clear", json!({}))?;
    assert_eq!(e.view(&json!({}))?["matchCount"], 0);
    Ok(())
}

#[test]
fn a_selection_is_copied_as_text() -> Check {
    let mut e = editor()?;
    select_word(&mut e, "Alpha")?;
    let copied = e.run("edit.copy", json!({}))?;
    assert_eq!(copied.result["text"].as_str().map(str::trim), Some("Alpha"));
    assert!(
        !e.view(&json!({}))?["selection"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    Ok(())
}

fn same(x: Vec<u8>, y: Vec<u8>) {
    assert_eq!(x.len(), y.len());
    assert!(x == y, "the saved files differ");
}

fn annotate(e: &mut PdfEditor) -> Check {
    select_word(e, "Alpha")?;
    e.run(
        "annot.highlight",
        json!({"time": 1_700_000_000, "author": "c1", "@id": "a-1"}),
    )?;
    e.run("annot.note", json!({"page": 0, "x": 300, "y": 120, "text": "check", "time": 1_700_000_100, "author": "c2", "@id": "a-2"}))?;
    e.run(
        "annot.rectangle",
        json!({"page": 0, "rect": [60, 200, 200, 240], "time": 1_700_000_200, "author": "c1", "@id": "a-3"}),
    )?;
    e.run("annot.ink", json!({"page": 0, "strokes": [[[10, 10], [40, 30], [80, 12]]], "time": 1_700_000_300, "author": "c2", "@id": "a-4"}))?;
    e.run("annot.freetext", json!({"page": 0, "rect": [60, 300, 240, 330], "text": "Hallo", "time": 1_700_000_400, "author": "c1", "@id": "a-5"}))?;
    Ok(())
}

#[test]
fn comments_appear_in_the_view_and_survive_a_reopen() -> Check {
    let mut e = editor()?;
    annotate(&mut e)?;
    let items = e.view(&json!({}))?["annotations"].clone();
    let subtypes: Vec<&str> = items
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["subtype"].as_str())
        .collect();
    for wanted in ["Highlight", "Text", "Square", "Ink", "FreeText"] {
        assert!(subtypes.contains(&wanted), "{wanted} in {subtypes:?}");
    }
    let saved = e.save("pdf")?;
    let mut again = PdfEditor::open("report.pdf", &saved)?;
    assert_eq!(
        again.view(&json!({}))?["annotations"]
            .as_array()
            .map(Vec::len),
        items.as_array().map(Vec::len)
    );
    Ok(())
}

#[test]
fn two_replicas_replaying_the_same_annotation_ops_save_identical_bytes() -> Check {
    let (mut a, mut b) = (editor()?, editor()?);
    annotate(&mut a)?;
    annotate(&mut b)?;
    same(a.save("pdf")?, b.save("pdf")?);
    let ops = [
        (
            "annot.note",
            json!({"page": 0, "x": 90, "y": 90, "text": "remote", "time": 1_700_001_000, "@id": "b-1"}),
        ),
        (
            "annot.oval",
            json!({"page": 0, "rect": [100, 400, 180, 460], "time": 1_700_001_100, "@id": "b-2"}),
        ),
    ];
    for (seq, (command, params)) in ops.into_iter().enumerate() {
        let op = acloud_editor::CommittedOp {
            seq: seq as i64 + 1,
            base_seq: 0,
            author: "other".into(),
            name: String::new(),
            command: command.into(),
            params,
        };
        a.apply_committed(&op)?;
        b.apply_committed(&op)?;
    }
    same(a.save("pdf")?, b.save("pdf")?);
    Ok(())
}

#[test]
fn a_filled_form_field_survives_save_and_reopen() -> Check {
    let mut e = PdfEditor::open("form.pdf", &with_form()?)?;
    let names: Vec<String> = e.view(&json!({}))?["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["name"].as_str().map(String::from))
        .collect();
    assert_eq!(names, ["name", "agree"]);
    e.run(
        "form.fill",
        json!({"name": "name", "value": "Anna Müller", "time": 1_700_000_000}),
    )?;
    e.run(
        "form.fill",
        json!({"name": "agree", "value": true, "time": 1_700_000_000}),
    )?;
    let saved = e.save("pdf")?;
    let mut again = PdfEditor::open("form.pdf", &saved)?;
    let fields = again.view(&json!({}))?["fields"].clone();
    assert_eq!(fields[0]["value"], json!(["Anna Müller"]));
    assert_ne!(fields[1]["value"], json!([]));
    assert!(fields[0]["widgets"][0]["w"].as_f64().unwrap_or(0.0) > 100.0);
    Ok(())
}

#[test]
fn page_operations_rotate_insert_move_delete_and_extract() -> Check {
    let mut e = editor()?;
    e.run("page.insertBlank", json!({"at": 1}))?;
    e.run("page.insertBlank", json!({"at": 2}))?;
    assert_eq!(e.state()["pages"], 3);
    e.run("page.rotate", json!({"pages": [0], "degrees": 90}))?;
    let first = e.view(&json!({}))?["pages"][0].clone();
    assert!(first["w"].as_f64() > first["h"].as_f64());
    e.run("page.move", json!({"pages": [2], "to": 0}))?;
    e.run("page.delete", json!({"pages": [1]}))?;
    assert_eq!(e.state()["pages"], 2);
    let extracted = e.run("page.extract", json!({"pages": [0]}))?;
    assert!(
        extracted.result["bytes"]
            .as_str()
            .is_some_and(|b| b.len() > 100)
    );
    assert_eq!(e.state()["pages"], 2);
    let saved = e.save("pdf")?;
    assert_eq!(PdfEditor::open("x.pdf", &saved)?.state()["pages"], 2);
    Ok(())
}

#[test]
fn undo_and_redo_restore_the_document() -> Check {
    let mut e = editor()?;
    e.run("page.insertBlank", json!({"at": 1}))?;
    assert_eq!(e.state()["pages"], 2);
    e.undo()?;
    assert_eq!(e.state()["pages"], 1);
    e.redo()?;
    assert_eq!(e.state()["pages"], 2);
    Ok(())
}

#[test]
fn applied_redaction_removes_the_text_from_the_saved_file() -> Check {
    let mut e = editor()?;
    select_word(&mut e, "4711")?;
    e.run("redact.mark", json!({"time": 1_700_000_000}))?;
    assert_eq!(e.view(&json!({}))?["redactionMarks"], 1);
    e.run("redact.apply", json!({}))?;
    let saved = e.save("pdf")?;
    let mut again = PdfEditor::open("r.pdf", &saved)?;
    assert_eq!(
        again.run("find.search", json!({"query": "4711"}))?.result["found"],
        0
    );
    assert!(
        again.run("find.search", json!({"query": "Omega"}))?.result["found"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    Ok(())
}

#[test]
fn hostile_bytes_and_foreign_commands_are_refused() {
    assert!(PdfEditor::open("x.pdf", b"not a pdf").is_err());
    assert!(PdfEditor::open("x.pdf", &[]).is_err());
    let Ok(mut e) = editor() else { return };
    assert!(e.run("file.save", json!({})).is_err());
    assert!(e.run("annot.nothing", json!({})).is_err());
    assert!(e.run("page.delete", json!({"pages": [9]})).is_err());
    assert!(e.run("annot.highlight", json!({})).is_err());
}

#[test]
fn the_table_of_collaboration_classes_in_the_docs_matches_the_registry() -> Check {
    let e = editor()?;
    let mut rows: Vec<String> = e
        .commands()
        .iter()
        .map(|c| {
            format!(
                "{}\t{}\t{}",
                c.id,
                c.collab,
                if c.replayable { "edits" } else { "no edit" }
            )
        })
        .collect();
    rows.sort();
    let table = rows.join("\n") + "\n";
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/editor-collab-classes-pdf.tsv"
    );
    if std::env::var("UPDATE_COLLAB_TABLE").is_ok() {
        std::fs::write(path, &table).map_err(failed)?;
    }
    let recorded = std::fs::read_to_string(path).map_err(failed)?;
    assert_eq!(
        recorded, table,
        "a command was added or reclassified: review it, then regenerate with UPDATE_COLLAB_TABLE=1"
    );
    Ok(())
}

#[test]
fn the_form_fixture_for_the_web_tests_opens_with_its_fields() -> Check {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../server/tests/fixtures/pdf/form.pdf"
    );
    if std::env::var("UPDATE_FIXTURES").is_ok() {
        std::fs::create_dir_all(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../server/tests/fixtures/pdf"
        ))
        .map_err(failed)?;
        std::fs::write(path, with_form()?).map_err(failed)?;
    }
    let bytes = std::fs::read(path).map_err(failed)?;
    let mut e = PdfEditor::open("form.pdf", &bytes)?;
    let view = e.view(&json!({}))?;
    assert_eq!(view["fields"].as_array().map(Vec::len), Some(2));
    assert!(
        e.run("find.search", json!({"query": "Secret"}))?.result["found"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    Ok(())
}

#![expect(clippy::expect_used)]

use std::io::{Cursor, Write};
use std::time::{Duration, Instant};

use acloud_office::{Limits, OfficeError, OfficeKind, OfficeModel, Package, open, save};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const TYPES: &str = "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/></Types>";
const ROOT_RELS: &str = "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>";
const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";

fn zip(parts: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, body) in parts {
        writer.start_file(name, options).expect("start");
        writer.write_all(&body).expect("write");
    }
    writer.finish().expect("finish").into_inner()
}

fn docx(body: &str, rels: &str) -> Vec<u8> {
    let document = format!(
        "<?xml version=\"1.0\"?><w:document {NS}><w:body>{body}<w:sectPr/></w:body></w:document>"
    );
    zip(vec![
        ("[Content_Types].xml".into(), TYPES.as_bytes().to_vec()),
        ("_rels/.rels".into(), ROOT_RELS.as_bytes().to_vec()),
        ("word/_rels/document.xml.rels".into(), format!("<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>").into_bytes()),
        ("word/document.xml".into(), document.into_bytes()),
    ])
}

fn open_doc(bytes: Vec<u8>) -> Result<acloud_office::Opened, OfficeError> {
    open(OfficeKind::Document, bytes, &Limits::STANDARD)
}

#[test]
fn a_zip_bomb_is_refused_without_being_inflated() {
    let started = Instant::now();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file("[Content_Types].xml", SimpleFileOptions::default())
        .expect("start");
    writer.write_all(TYPES.as_bytes()).expect("write");
    writer
        .start_file(
            "word/document.xml",
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .expect("start");
    let block = vec![b' '; 1024 * 1024];
    for _ in 0..300 {
        writer.write_all(&block).expect("write");
    }
    let bytes = writer.finish().expect("finish").into_inner();
    assert!(
        bytes.len() < 4 * 1024 * 1024,
        "the bomb itself is small: {}",
        bytes.len()
    );
    assert!(matches!(open_doc(bytes), Err(OfficeError::Limit(_))));
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn too_many_parts_are_refused() {
    let parts = (0..5000)
        .map(|n| (format!("word/media/p{n}.txt"), vec![b'x']))
        .collect();
    assert!(matches!(open_doc(zip(parts)), Err(OfficeError::Limit(_))));
}

#[test]
fn entity_expansion_and_doctypes_are_refused() {
    let bomb = "<?xml version=\"1.0\"?><!DOCTYPE d [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\"><!ENTITY c \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\">]>";
    let document = format!(
        "{bomb}<w:document {NS}><w:body><w:p><w:r><w:t>&c;</w:t></w:r></w:p></w:body></w:document>"
    );
    let bytes = zip(vec![
        ("[Content_Types].xml".into(), TYPES.as_bytes().to_vec()),
        ("_rels/.rels".into(), ROOT_RELS.as_bytes().to_vec()),
        ("word/document.xml".into(), document.into_bytes()),
    ]);
    assert!(matches!(open_doc(bytes), Err(OfficeError::Unsafe(_))));
}

#[test]
fn unknown_entities_are_refused() {
    let bytes = docx("<w:p><w:r><w:t>&xxe;</w:t></w:r></w:p>", "");
    assert!(open_doc(bytes).is_err());
}

#[test]
fn a_huge_xml_part_is_refused() {
    let big = "a".repeat(60 * 1024 * 1024);
    let bytes = docx(&format!("<w:p><w:r><w:t>{big}</w:t></w:r></w:p>"), "");
    assert!(matches!(open_doc(bytes), Err(OfficeError::Limit(_))));
}

#[test]
fn deeply_nested_xml_is_refused() {
    let depth = 5000;
    let body = format!(
        "{}{}",
        "<w:sdt><w:sdtContent>".repeat(depth),
        "</w:sdtContent></w:sdt>".repeat(depth)
    );
    assert!(matches!(
        open_doc(docx(&body, "")),
        Err(OfficeError::Limit(_))
    ));
}

#[test]
fn part_names_that_escape_the_package_are_refused() {
    for name in [
        "../evil.xml",
        "/etc/passwd",
        "word\\..\\evil.xml",
        "a/../../b.xml",
        "c:/x.xml",
        "word/./x.xml",
    ] {
        let bytes = zip(vec![
            ("[Content_Types].xml".into(), TYPES.as_bytes().to_vec()),
            (name.into(), b"x".to_vec()),
        ]);
        let result = Package::open(bytes, Limits::STANDARD);
        assert!(matches!(result, Err(OfficeError::Unsafe(_))), "{name}");
    }
}

#[test]
fn external_relationships_are_never_followed_and_stay_in_the_file() {
    let rels = "<Relationship Id=\"rId9\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"http://127.0.0.1:9/x.png\" TargetMode=\"External\"/><Relationship Id=\"rId8\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"file:///etc/passwd\" TargetMode=\"External\"/>";
    let body = "<w:p><w:r><w:drawing><wp:inline xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><wp:extent cx=\"100\" cy=\"100\"/><a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:link=\"rId9\"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:hyperlink r:id=\"rId8\"><w:r><w:t>passwd</w:t></w:r></w:hyperlink></w:p>";
    let bytes = docx(body, rels);
    let opened = open_doc(bytes.clone()).expect("open");
    let json = serde_json::to_string(&opened.model).expect("json");
    assert!(
        !json.contains("\"image\""),
        "an external image must not become an image node"
    );
    assert!(
        json.contains("file:///etc/passwd"),
        "the link text is kept, nothing is fetched or rewritten"
    );
    let saved = save(
        OfficeKind::Document,
        bytes.clone(),
        &opened.model,
        &Limits::STANDARD,
    )
    .expect("save");
    let mut package = Package::open(saved, Limits::STANDARD).expect("package");
    assert_eq!(
        package
            .read_text("word/_rels/document.xml.rels")
            .expect("rels")
            .matches("External")
            .count(),
        2
    );
}

#[test]
fn unknown_opaque_references_are_refused_on_save() {
    let bytes = docx("<w:p><w:r><w:t>hi</w:t></w:r></w:p>", "");
    let mut opened = open_doc(bytes.clone()).expect("open");
    let OfficeModel::Document(document) = &mut opened.model else {
        panic!("kind")
    };
    let block = acloud_office::DocNode {
        kind: "opaqueBlock".into(),
        attrs: Some(
            [
                ("id".to_owned(), "n_1".into()),
                ("ref".to_owned(), "x999".into()),
                ("label".to_owned(), "x".into()),
            ]
            .into_iter()
            .collect(),
        ),
        ..Default::default()
    };
    document.doc.content.as_mut().expect("content").push(block);
    let result = save(
        OfficeKind::Document,
        bytes,
        &opened.model,
        &Limits::STANDARD,
    );
    assert!(matches!(result, Err(OfficeError::Model(_))), "{result:?}");
}

#[test]
fn the_child_process_reports_limits_and_refuses_hostile_input() {
    let program = env!("CARGO_BIN_EXE_acloud-office");
    let run = |args: &[&str], input: &[u8]| {
        let mut child = std::process::Command::new(program)
            .args(args)
            .env_clear()
            .envs(std::env::vars().filter(|(name, _)| name == "ACLOUD_ALLOW_UNCONFINED"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn");
        let mut stdin = child.stdin.take().expect("stdin");
        let data = input.to_vec();
        let feeder = std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
        let output = child.wait_with_output().expect("wait");
        let _ = feeder.join();
        output
    };
    let good = run(
        &["open", "document"],
        &docx("<w:p><w:r><w:t>child</w:t></w:r></w:p>", ""),
    );
    assert!(good.status.success() && String::from_utf8_lossy(&good.stdout).contains("child"));
    let garbage = run(&["open", "document"], b"this is not a zip");
    assert_eq!(garbage.status.code(), Some(2));
    let reported = |output: &std::process::Output, code: &str| {
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .any(|l| l.starts_with(code))
    };
    assert!(reported(&garbage, "package: "));
    let big = docx(
        &format!(
            "<w:p><w:r><w:t>{}</w:t></w:r></w:p>",
            "a".repeat(60 * 1024 * 1024)
        ),
        "",
    );
    let refused = run(&["open", "document"], &big);
    assert!(reported(&refused, "limit: "));
    let blank = run(&["blank", "document"], b"");
    assert!(blank.status.success() && blank.stdout.starts_with(b"PK"));
    let unknown = run(&["open", "nonsense"], b"");
    assert_eq!(unknown.status.code(), Some(2));
}

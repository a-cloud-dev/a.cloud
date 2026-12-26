use mailcraft_html::to_text;

use super::html_of_document;

#[test]
fn a_text_becomes_clean_mail_and_a_text_version() {
    let document = r##"{"type":"doc","content":[
        {"type":"paragraph","content":[{"type":"text","text":"Hello <script>x</script> "},{"type":"text","text":"site","marks":[{"type":"link","attrs":{"href":"https://example.org"}},{"type":"bold"}]}]},
        {"type":"paragraph","content":[{"type":"text","text":"bad","marks":[{"type":"link","attrs":{"href":"javascript:x"}},{"type":"textStyle","attrs":{"color":"red;position:fixed"}}]}]},
        {"type":"paragraph","attrs":{"list":{"kind":"bullet","level":0}},"content":[{"type":"text","text":"first"}]},
        {"type":"paragraph","attrs":{"list":{"kind":"bullet","level":1}},"content":[{"type":"text","text":"inner"}]},
        {"type":"image","attrs":{"src":"https://track.example/p.gif"}},
        {"type":"paragraph","content":[{"type":"image","attrs":{"src":"data:image/png;base64,AA"}}]}
    ]}"##;
    let html = html_of_document(document).unwrap();
    assert!(html.contains("&lt;script&gt;"), "{html}");
    assert!(html.contains("<a href=\"https://example.org\"><b>site</b></a>"));
    assert!(html.contains("<ul><li>first</li><ul><li>inner</li></ul></ul>"));
    for gone in ["javascript", "position", "track.example", "data:"] {
        assert!(!html.contains(gone), "{gone}: {html}");
    }
    let text = to_text(&html);
    assert!(
        text.contains("site <https://example.org>") && text.contains("first"),
        "{text}"
    );
}

#[test]
fn what_is_no_text_or_nested_without_end_is_refused() {
    let deep = format!(
        "{}{}",
        r#"{"type":"doc","content":["#.to_owned() + &r#"{"type":"panel","content":["#.repeat(60),
        "]}".repeat(61)
    );
    for bad in [
        "",
        "[]",
        r#"{"type":"paragraph"}"#,
        &deep,
        &"a".repeat(600_000),
    ] {
        assert!(html_of_document(bad).is_err(), "{}", bad.len());
    }
}

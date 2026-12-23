use std::time::Instant;

use serde_json::Value;

use super::{MailAddresses, drawn};

fn mail(content_type: &str, body: &str) -> Vec<u8> {
    format!("From: a@example.org\r\nSubject: s\r\nMIME-Version: 1.0\r\nContent-Type: {content_type}\r\n\r\n{body}")
        .into_bytes()
}

fn html(body: &str) -> Vec<u8> {
    mail("text/html; charset=utf-8", body)
}

fn shown() -> Option<MailAddresses<'static>> {
    Some(MailAddresses {
        base: "/apps/inbox/mail/7",
        show_remote: false,
    })
}

fn written(raw: &[u8]) -> (String, Vec<String>, bool) {
    let (blocks, remote, cut) = drawn(raw, shown());
    (Value::Array(blocks).to_string(), remote, cut)
}

#[test]
fn scripts_handlers_and_script_addresses_leave_only_their_words() {
    let hostile = r#"<script>steal()</script><style>body{position:fixed}</style>
        <p onclick="steal()" style="position:fixed;top:0;left:0;z-index:9999">Hello</p>
        <a href="javascript:steal()">one</a> <a href="JaVaScRiPt:steal()">two</a>
        <a href="data:text/html,<script>x</script>">three</a> <a href="file:///etc">four</a>
        <a href="tel:123">five</a> <a href="https://example.org/x">six</a>
        <iframe src="https://evil.example"></iframe><form action="https://evil.example"><input></form>
        <svg onload="steal()"><a href="javascript:x">s</a></svg><object data="https://evil.example"></object>
        <meta http-equiv="refresh" content="0;url=https://evil.example">"#;
    let (blocks, remote, _) = written(&html(hostile));
    for gone in [
        "steal",
        "script",
        "javascript",
        "data:",
        "file:",
        "tel:",
        "position",
        "onclick",
        "onload",
        "evil",
    ] {
        assert!(!blocks.to_lowercase().contains(gone), "{gone}: {blocks}");
    }
    assert!(blocks.contains("Hello") && blocks.contains("https://example.org/x"));
    assert!(remote.is_empty());
}

#[test]
fn remote_pictures_are_counted_and_not_named_until_allowed_and_tracking_pixels_are_left_out() {
    let body = r#"<img src="https://cdn.example/banner.png" alt="Banner" width="600" height="90">
        <img src="https://track.example/open.gif?u=1" width="1" height="1">
        <div style="background:url(https://track.example/bg.png)">x</div>
        <img src="data:image/png;base64,AAAA" alt="inline data">"#;
    let (blocks, remote, _) = written(&html(body));
    assert_eq!(remote, ["https://cdn.example/banner.png"]);
    assert!(!blocks.contains("example/"), "{blocks}");
    let (allowed, _, _) = drawn(
        &html(body),
        Some(MailAddresses {
            base: "/apps/inbox/mail/7",
            show_remote: true,
        }),
    );
    let allowed = Value::Array(allowed).to_string();
    assert!(
        allowed.contains("/apps/inbox/mail/7/pictures/0"),
        "{allowed}"
    );
    assert!(!allowed.contains("cdn.example"));
}

#[test]
fn a_picture_of_the_message_points_at_its_part() {
    let raw = mail(
        "multipart/related; boundary=b",
        "--b\r\nContent-Type: text/html\r\n\r\n<img src=\"cid:logo@x\" alt=\"Logo\"><img src=\"cid:missing\" alt=\"gone\">\r\n--b\r\nContent-Type: image/png\r\nContent-ID: <logo@x>\r\nContent-Disposition: inline\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--b--\r\n",
    );
    let (blocks, _, _) = written(&raw);
    assert!(blocks.contains("/apps/inbox/mail/7/parts/0"), "{blocks}");
    assert!(blocks.contains("gone"));
}

#[test]
fn tables_nested_a_thousand_deep_and_ten_megabytes_stay_bounded() {
    let deep = format!(
        "{}core{}",
        "<table><tr><td>".repeat(1000),
        "</td></tr></table>".repeat(1000)
    );
    let (blocks, _, _) = written(&html(&deep));
    assert!(blocks.contains("core"));
    assert!(blocks.matches("\"rows\"").count() <= 20, "{}", blocks.len());
    for huge in [
        "<p>abcdefghij</p>".repeat(600_000),
        "<b>x</b>y".repeat(1_100_000),
        "a".repeat(10 << 20),
    ] {
        let started = Instant::now();
        let (blocks, _, cut) = written(&html(&huge));
        assert!(cut);
        assert!(blocks.len() < 8 << 20, "{}", blocks.len());
        assert!(started.elapsed().as_secs() < 30);
    }
}

#[test]
fn broken_charsets_and_broken_markup_still_read() {
    for (charset, bytes) in [
        ("utf-8", &b"ok \xff\xfe\xc3 end"[..]),
        ("x-no-such", &b"ok end"[..]),
        ("utf-16", &b"ok"[..]),
    ] {
        let mut raw = mail(&format!("text/html; charset={charset}"), "<p>");
        raw.extend_from_slice(bytes);
        raw.extend_from_slice(b"<div><table><td><<<a href='");
        written(&raw);
    }
    written(b"\x00\x01\x02");
}

#[test]
fn a_text_message_becomes_blocks_with_quotes_and_links() {
    let (blocks, _, _) = written(&mail(
        "text/plain",
        "See https://example.org/a\r\n\r\n> earlier words\r\n",
    ));
    assert!(blocks.contains("\"quote\":1"), "{blocks}");
    assert!(blocks.contains("\"link\":\"https://example.org/a\""));
}

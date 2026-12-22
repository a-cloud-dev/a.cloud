#![expect(clippy::unwrap_used)]

use acloud_mail::submission::{Attachment, Outgoing, Recipient, build, recipient};
use mail_parser::MessageParser;

fn outgoing() -> Outgoing {
    Outgoing {
        from: Recipient {
            name: "Ann".to_owned(),
            address: "ann@here.example".to_owned(),
        },
        to: vec![recipient("Bob <bob@there.example>").unwrap()],
        cc: Vec::new(),
        bcc: vec![recipient("hidden@there.example").unwrap()],
        subject: "Plan\r\nBcc: evil@x.example".to_owned(),
        body: "line one\r\nline two".to_owned(),
        message_id: "id1@here.example".to_owned(),
        date: 1_800_000_000,
        in_reply_to: Some("parent@there.example".to_owned()),
        references: vec!["parent@there.example".to_owned()],
        inline_images: Vec::new(),
        attachments: vec![Attachment {
            name: "a.txt".to_owned(),
            content_type: "text/plain".to_owned(),
            data: b"payload".to_vec(),
        }],
    }
}

#[test]
fn a_built_message_reads_back_and_keeps_bcc_out_of_the_delivered_copy() {
    let delivered = build(&outgoing(), false).unwrap();
    let text = String::from_utf8_lossy(&delivered).to_lowercase();
    assert!(!text.contains("hidden@there.example") && !text.contains("\r\nbcc:"));
    let parsed = MessageParser::default().parse(&delivered).unwrap();
    assert!(parsed.bcc().is_none());
    let to = parsed.to().and_then(|to| to.mailboxes().next()).unwrap();
    assert_eq!(to.address(), Some("bob@there.example"));
    let text = parsed.body_text(0).unwrap();
    assert_eq!(text.lines().collect::<Vec<_>>(), ["line one", "line two"]);
    let attached = parsed.attachments().next().unwrap();
    assert_eq!(attached.attachment_name(), Some("a.txt"));
    assert_eq!(attached.decoded().as_ref(), b"payload");
    let stored = build(&outgoing(), true).unwrap();
    let kept = MessageParser::default().parse(&stored).unwrap();
    let hidden = kept.bcc().and_then(|bcc| bcc.mailboxes().next()).unwrap();
    assert_eq!(hidden.address(), Some("hidden@there.example"));
}

#[test]
fn recipients_must_be_plain_addresses() {
    assert!(recipient("a@b.example").is_ok());
    assert!(recipient("\"A\" <a@b.example>").is_ok());
    assert!(recipient("a b@c.example").is_err());
    assert!(recipient("no-at-sign").is_err());
}

#[test]
fn text_markup_becomes_safe_html_with_a_plain_alternative() {
    let html = acloud_mail::submission::to_html(
        "Hello **bold** and *soft* [site](https://x.example) <b>raw</b>\n- one\n- two\n> quoted",
        0,
    );
    assert!(html.contains("<strong>bold</strong>") && html.contains("<em>soft</em>"));
    assert!(html.contains("<a href=\"https://x.example\">site</a>"));
    assert!(html.contains("&lt;b&gt;raw&lt;/b&gt;") && !html.contains("<b>"));
    assert!(html.contains("<ul><li>one</li><li>two</li></ul>") && html.contains("<blockquote"));
    let unsafe_link =
        acloud_mail::submission::to_html("[x](javascript:alert(1)) [y](data:text/html,1)", 0);
    assert!(!unsafe_link.contains("href"));
    let picture = acloud_mail::submission::to_html("![logo](inline:1) ![gone](inline:2)", 1);
    assert!(picture.contains("cid:inline1") && !picture.contains("cid:inline2"));
    assert_eq!(
        acloud_mail::submission::to_plain("a ![logo](inline:1) b"),
        "a [logo] b"
    );
}

#[test]
fn a_message_with_markup_and_a_picture_carries_both_bodies() {
    let mut message = outgoing();
    message.body = "See **this** ![pic](inline:1)".to_owned();
    message.inline_images = vec![Attachment {
        name: "pic.png".to_owned(),
        content_type: "image/png".to_owned(),
        data: vec![1, 2, 3],
    }];
    let raw = build(&message, false).unwrap();
    let parsed = MessageParser::default().parse(&raw).unwrap();
    let text = parsed.body_text(0).unwrap();
    assert!(text.contains("[pic]") && !text.contains("inline:1"));
    let html = parsed.body_html(0).unwrap();
    assert!(html.contains("<strong>this</strong>"));
    assert!(
        parsed
            .parts()
            .any(|part| part.content_id() == Some("inline1"))
    );
}

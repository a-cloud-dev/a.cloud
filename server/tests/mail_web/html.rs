use acloud_core::mail::Query;
use bytes::Bytes;
use laravel::testing::prelude::*;

use crate::mail_web::world::{Setup, setup};

async fn deliver(s: &Setup, subject: &str, html: &str) -> (i64, i64, i64) {
    let raw = format!(
        "From: Newsletter <news@elsewhere.example>\r\nTo: alice@here.example\r\nSubject: {subject}\r\nMessage-ID: <{subject}@elsewhere.example>\r\nDate: Mon, 14 Dec 2026 11:00:00 +0000\r\nMIME-Version: 1.0\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{html}\r\n"
    );
    s.cloud
        .mail
        .deliver(&[s.alice.user.id], Bytes::from(raw))
        .await
        .expect("deliver");
    let found = s
        .cloud
        .mail
        .search(s.alice.user.id, Some(s.inbox), &Query::default())
        .await
        .expect("search");
    let row = found
        .iter()
        .find(|row| row.subject == subject)
        .expect("delivered");
    (row.mailbox_id, row.uid, row.thread_id)
}

const HOSTILE: &str = "<h1>Weekly</h1><p style=\"color:#222\">Hello <a href=\"https://ok.example/read\">read on</a></p>\
    <script>alert('x')</script><style>p{background:url(https://css.example/t.png)}</style>\
    <a href=\"javascript:alert(2)\">js</a><a href=\"data:text/html,<b>x</b>\">data</a>\
    <img src=\"javascript:alert(3)\"><img src=\"data:text/html,<b>x</b>\">\
    <img src=\"https://t.example/open.gif\" width=\"1\" height=\"1\">\
    <img src=\"https://cdn.example/banner.png\" width=\"600\" alt=\"Banner\">\
    <table><tr><td style=\"background:#ffffff\">cell <b>bold</b></td></tr></table>";

#[laravel::test(app = crate::support::app)]
async fn hostile_html_reaches_the_page_only_as_inert_blocks(app: Application) {
    let s = setup(&app).await;
    let (_, _, thread) = deliver(&s, "hostile", HOSTILE).await;
    let page = app
        .get(format!("/mail?thread={thread}"))
        .acting_as(&s.alice)
        .await;
    let text = page.text();
    for forbidden in [
        "alert(",
        "javascript:",
        "data:text/html",
        "css.example",
        "open.gif",
    ] {
        assert!(
            !text.contains(forbidden),
            "{forbidden} leaked into the page"
        );
    }
    page.assert_inertia()
        .equals("thread.messages.0.body.remoteImages", 1)
        .equals("thread.messages.0.body.blocks.0.kind", "heading")
        .equals(
            "thread.messages.0.body.blocks.1.spans.1.link",
            "https://ok.example/read",
        );
}

#[laravel::test(app = crate::support::app)]
async fn deeply_nested_and_very_large_html_still_loads(app: Application) {
    let s = setup(&app).await;
    let nested = format!("{}deep{}", "<div>".repeat(4000), "</div>".repeat(4000));
    let tables = format!(
        "{}cell{}",
        "<table><tr><td>".repeat(300),
        "</td></tr></table>".repeat(300)
    );
    let huge = format!("<p>{}</p>", "word ".repeat(600_000));
    for (name, html) in [("nested", nested), ("tables", tables), ("huge", huge)] {
        let (_, _, thread) = deliver(&s, name, &html).await;
        app.get(format!("/mail?thread={thread}"))
            .acting_as(&s.alice)
            .await
            .assert_ok()
            .assert_inertia()
            .has("thread.messages.0.body.blocks");
    }
}

#[laravel::test(app = crate::support::app)]
async fn the_picture_proxy_fetches_only_what_the_message_names_and_only_for_its_reader(
    app: Application,
) {
    let s = setup(&app).await;
    let base = format!("/mail/messages/{}/{}/remote", s.inbox, s.uid);
    app.get(&base).acting_as(&s.alice).await.assert_not_found();
    app.get(format!("{base}?src=https://other.example/x.png"))
        .acting_as(&s.alice)
        .await
        .assert_not_found();
    app.get(format!("{base}?src=https://127.0.0.1/x.png"))
        .acting_as(&s.alice)
        .await
        .assert_not_found();
    app.get(format!("{base}?src=https://tracker.example/p.gif"))
        .acting_as(&s.bob)
        .await
        .assert_not_found();
    app.get(format!("{base}?src=https://tracker.example/p.gif"))
        .await
        .assert_redirect_to("/login");
    let named = app
        .get(format!("{base}?src=https://tracker.example/p.gif"))
        .acting_as(&s.alice)
        .await;
    named.assert_status(502);
    named.assert_header("x-content-type-options", "nosniff");
    named.assert_header("referrer-policy", "no-referrer");
}

#[laravel::test(app = crate::support::app)]
async fn a_private_address_that_the_message_names_is_never_fetched(app: Application) {
    let s = setup(&app).await;
    let html = "<img src=\"https://127.0.0.1:1/x.png\" width=\"20\"><img src=\"https://localhost/y.png\" width=\"20\">";
    let (mailbox, uid, _) = deliver(&s, "private", html).await;
    for target in ["https://127.0.0.1:1/x.png", "https://localhost/y.png"] {
        app.get(format!(
            "/mail/messages/{mailbox}/{uid}/remote?src={target}"
        ))
        .acting_as(&s.alice)
        .await
        .assert_status(502);
    }
}

#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::wiki::{Grantee, Role, SpaceFields, SpaceStarter, blank_document};
use app::support::Account;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nthe rest of a generated test image";

struct Setup {
    page: i64,
}

async fn page_with_text(app: &Application, owner: &Account, key: &str) -> Setup {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let fields = SpaceFields {
        key: key.to_owned(),
        name: format!("Space {key}"),
        color: "#1a73e8".to_owned(),
        ..SpaceFields::default()
    };
    let space = cloud
        .wiki
        .create_space(owner.user.id, &fields, SpaceStarter::Blank, "en")
        .await
        .expect("space");
    let page = space.home_page_id.expect("home");
    let mut model = blank_document();
    model["doc"]["content"] = json!([
        {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": "Quarterly plan"}]},
        {"type": "paragraph", "content": [{"type": "text", "text": "Ship the attachments"}]}
    ]);
    cloud
        .wiki
        .publish(owner.user.id, page, None, Some(model), None, "")
        .await
        .expect("publish");
    Setup { page }
}

async fn upload(
    app: &Application,
    who: &Account,
    page: i64,
    name: &str,
    mime: &str,
    body: &[u8],
) -> TestResponse {
    app.post(format!("/wiki/pages/{page}/attachments?name={name}"))
        .acting_as(who)
        .header("content-type", mime)
        .header("accept", "application/json")
        .body(body.to_vec())
        .await
}

#[laravel::test(app = support::suite_app)]
async fn attachments_upload_serve_safely_and_stay_behind_the_page_rights(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let setup = page_with_text(&app, &alice, "ATT").await;
    let created = upload(&app, &alice, setup.page, "logo.png", "image/png", PNG).await;
    created.assert_created();
    let entry: Value = created.json();
    let id = entry["id"].as_i64().expect("id");
    assert_eq!(entry["url"], format!("/wiki/attachments/{id}"));
    assert_eq!(entry["mime"], "image/png");
    let shown = app
        .get(format!("/wiki/attachments/{id}"))
        .acting_as(&alice)
        .await;
    shown
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("content-disposition", "inline");
    let script = upload(
        &app,
        &alice,
        setup.page,
        "page.html",
        "text/html",
        b"<script>1</script>",
    )
    .await;
    script.assert_created();
    let script_id = script.json()["id"].as_i64().expect("id");
    app.get(format!("/wiki/attachments/{script_id}"))
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_header("content-type", "application/octet-stream")
        .assert_header_contains("content-disposition", "attachment");
}

#[laravel::test(app = support::suite_app)]
async fn strangers_cannot_list_read_add_or_remove_attachments(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let setup = page_with_text(&app, &alice, "STR").await;
    let id = upload(&app, &alice, setup.page, "logo.png", "image/png", PNG)
        .await
        .json()["id"]
        .as_i64()
        .expect("id");
    app.get(format!("/wiki/attachments/{id}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get(format!("/wiki/pages/{}/attachments", setup.page))
        .acting_as(&bob)
        .await
        .assert_not_found();
    upload(&app, &bob, setup.page, "x.png", "image/png", PNG)
        .await
        .assert_not_found();
    app.delete(format!("/wiki/attachments/{id}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    let listed = app
        .get(format!("/wiki/pages/{}/attachments", setup.page))
        .acting_as(&alice)
        .await;
    listed.assert_ok();
    assert_eq!(listed.json().as_array().expect("list").len(), 1);
    app.delete(format!("/wiki/attachments/{id}"))
        .acting_as(&alice)
        .await
        .assert_no_content();
    app.get(format!("/wiki/attachments/{id}"))
        .acting_as(&alice)
        .await
        .assert_not_found();
}

#[laravel::test(app = support::suite_app)]
async fn viewers_read_attachments_but_cannot_add_or_remove_them(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let vera = support::member(&app, "vera", false).await;
    let setup = page_with_text(&app, &alice, "VIEW").await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let space = cloud
        .wiki
        .page(alice.user.id, setup.page)
        .await
        .expect("page")
        .space_id;
    cloud
        .wiki
        .set_space_grant(
            alice.user.id,
            space,
            &Grantee::User(vera.user.id),
            Some(Role::View),
        )
        .await
        .expect("grant");
    let id = upload(&app, &alice, setup.page, "a.txt", "text/plain", b"hello")
        .await
        .json()["id"]
        .as_i64()
        .expect("id");
    app.get(format!("/wiki/attachments/{id}"))
        .acting_as(&vera)
        .await
        .assert_ok();
    upload(&app, &vera, setup.page, "b.txt", "text/plain", b"hi")
        .await
        .assert_forbidden();
    app.delete(format!("/wiki/attachments/{id}"))
        .acting_as(&vera)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::suite_app)]
async fn pages_export_as_pdf_and_docx_for_readers_only(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let setup = page_with_text(&app, &alice, "EXP").await;
    let pdf = app
        .get(format!("/wiki/pages/{}/export.pdf", setup.page))
        .acting_as(&alice)
        .await;
    pdf.assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "attachment");
    assert!(pdf.text().starts_with("%PDF-1.5"));
    app.get(format!("/wiki/pages/{}/export.pdf", setup.page))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get(format!("/wiki/pages/{}/export.docx", setup.page))
        .acting_as(&bob)
        .await
        .assert_not_found();
    let docx = app
        .get(format!("/wiki/pages/{}/export.docx", setup.page))
        .acting_as(&alice)
        .await;
    docx.assert_ok()
        .assert_header_contains("content-disposition", "Home.docx");
    assert!(docx.text().starts_with("PK"));
}

fn real_png() -> Vec<u8> {
    let mut data = Vec::new();
    image::RgbImage::from_fn(6, 4, |x, y| {
        image::Rgb([
            200,
            u8::try_from(x * 30).unwrap_or(0),
            u8::try_from(y * 40).unwrap_or(0),
        ])
    })
    .write_to(
        &mut std::io::Cursor::new(&mut data),
        image::ImageFormat::Png,
    )
    .expect("png");
    data
}

async fn publish_images(app: &Application, owner: &Account, page: i64, ids: &[i64]) {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let mut model = blank_document();
    let mut blocks = vec![
        json!({"type": "paragraph", "content": [{"type": "text", "text": "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} 25 \u{20ac}"}]}),
    ];
    blocks.extend(ids.iter().map(|id| json!({"type": "image", "attrs": {"src": format!("/wiki/attachments/{id}"), "alt": "chart"}})));
    model["doc"]["content"] = Value::Array(blocks);
    cloud
        .wiki
        .publish(owner.user.id, page, None, Some(model), None, "")
        .await
        .expect("publish");
}

#[laravel::test(app = support::suite_app)]
async fn pdf_exports_keep_unicode_text_and_embed_only_images_of_the_same_page(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let mine = page_with_text(&app, &alice, "PIM").await;
    let other = page_with_text(&app, &alice, "PIO").await;
    let own = upload(&app, &alice, mine.page, "a.png", "image/png", &real_png()).await;
    let own_id = own.json()["id"].as_i64().expect("id");
    let foreign = upload(&app, &alice, other.page, "b.png", "image/png", &real_png()).await;
    let foreign_id = foreign.json()["id"].as_i64().expect("id");
    publish_images(&app, &alice, mine.page, &[own_id]).await;
    let pdf = app
        .get(format!("/wiki/pages/{}/export.pdf", mine.page))
        .acting_as(&alice)
        .await;
    pdf.assert_ok();
    let body = pdf.text();
    assert_eq!(body.matches("/Subtype /Image").count(), 1);
    assert!(body.contains("/CIDFontType2"));
    publish_images(&app, &alice, mine.page, &[foreign_id]).await;
    let leaked = app
        .get(format!("/wiki/pages/{}/export.pdf", mine.page))
        .acting_as(&alice)
        .await;
    leaked.assert_ok();
    assert!(!leaked.text().contains("/Subtype /Image"));
    app.get(format!("/wiki/pages/{}/export.pdf", mine.page))
        .acting_as(&bob)
        .await
        .assert_not_found();
}

#[laravel::test(app = support::suite_app)]
async fn the_start_page_lists_recent_wiki_pages_the_person_may_see(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let setup = page_with_text(&app, &alice, "TODAY").await;
    app.get("/home")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("home.wiki.0.id", setup.page)
        .equals("home.wiki.0.spaceKey", "TODAY");
    app.get("/home")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .missing("home.wiki.0");
}

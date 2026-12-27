#![expect(clippy::expect_used)]

use crate::{helpers, support};
use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn root_of(app: &Application, user_id: i64) -> i64 {
    let cloud = app.resolve::<Cloud>().await;

    cloud.files().root(user_id).await.expect("root").node.id
}

pub(crate) async fn upload(
    app: &Application,
    account: &app::support::Account,
    name: &str,
    body: Vec<u8>,
    extra: &str,
) -> TestResponse {
    let parent = root_of(app, account.user.id).await;

    app.put(format!("/files?parentId={parent}&name={name}{extra}"))
        .acting_as(account)
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .body(body)
        .await
}

#[laravel::test(app = support::app)]
async fn large_uploads_stream_past_the_in_memory_limit(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let body = vec![7_u8; 5 * 1024 * 1024];

    let response = upload(&app, &account, "big.bin", body, "").await;

    response
        .assert_created()
        .assert_json(json!({"name": "big.bin", "size": 5 * 1024 * 1024}));
}

#[laravel::test(app = support::app)]
async fn uploads_ask_on_conflict_and_rename_or_replace_when_told_to(app: Application) {
    let account = support::member(&app, "alice", false).await;

    upload(&app, &account, "report.txt", b"one".to_vec(), "")
        .await
        .assert_created();
    upload(&app, &account, "report.txt", b"two".to_vec(), "")
        .await
        .assert_status(409)
        .assert_json(json!({"code": "already_exists"}));
    upload(
        &app,
        &account,
        "report.txt",
        b"two".to_vec(),
        "&onConflict=rename",
    )
    .await
    .assert_created()
    .assert_json(json!({"name": "report (1).txt"}));
    upload(
        &app,
        &account,
        "report.txt",
        b"three".to_vec(),
        "&onConflict=replace",
    )
    .await
    .assert_ok()
    .assert_json(json!({"name": "report.txt", "size": 5}));
}

#[laravel::test(app = support::app)]
async fn content_supports_ranges_etags_and_conditional_requests(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let created = upload(&app, &account, "hello.txt", b"hello world".to_vec(), "").await;
    let entry = created.json();
    let id = entry["id"].as_i64().expect("id");
    let url = format!("/files/{id}/content");

    let part = app
        .get(&url)
        .acting_as(&account)
        .header("range", "bytes=0-4")
        .await;
    part.assert_status(206)
        .assert_header("content-range", "bytes 0-4/11");
    assert_eq!(part.text(), "hello");

    let tail = app
        .get(&url)
        .acting_as(&account)
        .header("range", "bytes=-5")
        .await;
    assert_eq!(tail.text(), "world");

    app.get(&url)
        .acting_as(&account)
        .header("range", "bytes=50-")
        .await
        .assert_status(416);

    let full = app.get(&url).acting_as(&account).await;
    full.assert_ok()
        .assert_header_present("etag")
        .assert_header("accept-ranges", "bytes");
    let etag = full.header("etag").expect("etag").to_owned();
    app.get(&url)
        .acting_as(&account)
        .header("if-none-match", etag)
        .await
        .assert_status(304);
}

#[laravel::test(app = support::app)]
async fn only_safe_types_are_shown_inline_and_everything_is_sandboxed(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let cases = [
        ("pic.png", "inline", "image/png"),
        ("note.txt", "inline", "text/plain"),
        ("page.html", "inline", "text/plain"),
        ("vector.svg", "attachment", "application/octet-stream"),
        ("tool.exe", "attachment", "application/octet-stream"),
    ];
    for (name, disposition, mime) in cases {
        let id = upload(
            &app,
            &account,
            name,
            b"<script>alert(1)</script>".to_vec(),
            "",
        )
        .await
        .json()["id"]
            .as_i64()
            .expect("id");
        let served = app
            .get(format!("/files/{id}/content"))
            .acting_as(&account)
            .await;

        served
            .assert_ok()
            .assert_header_contains("content-disposition", disposition)
            .assert_header_contains("content-type", mime)
            .assert_header("x-content-type-options", "nosniff")
            .assert_header_contains("content-security-policy", "sandbox");
    }
    let id = upload(&app, &account, "note2.txt", b"x".to_vec(), "")
        .await
        .json()["id"]
        .as_i64()
        .expect("id");
    app.get(format!("/files/{id}/content?download=1"))
        .acting_as(&account)
        .await
        .assert_header_contains("content-disposition", "attachment");
}

#[laravel::test(app = support::app)]
async fn users_cannot_see_each_others_files(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let id = upload(&app, &alice, "private.txt", b"secret".to_vec(), "")
        .await
        .json()["id"]
        .as_i64()
        .expect("id");

    for path in [
        format!("/files/{id}"),
        format!("/files/{id}/content"),
        format!("/files/{id}/versions"),
    ] {
        app.get(&path)
            .acting_as(&bob)
            .header("accept", "application/json")
            .await
            .assert_not_found();
    }
    app.post("/files/actions")
        .acting_as(&bob)
        .header("x-inertia", "true")
        .json(json!({"action": "trash", "ids": [id]}))
        .header("accept", "text/html, application/xhtml+xml")
        .await
        .assert_invalid_messages(&[(&format!("files.{id}"), "not_found")]);
    app.get(format!("/files/{id}"))
        .acting_as(&alice)
        .await
        .assert_ok();
}

#[laravel::test(app = support::app)]
async fn thumbnails_are_webp_cached_and_revalidated(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let mut png = Vec::new();
    let picture = image::RgbImage::from_pixel(600, 300, image::Rgb([200, 30, 30]));
    image::DynamicImage::ImageRgb8(picture)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("encode");
    let created = upload(&app, &account, "photo.png", png, "").await;
    created
        .assert_created()
        .assert_json(json!({"hasThumbnail": true}));
    let id = created.json()["id"].as_i64().expect("id");

    let thumbnail = app
        .get(format!("/files/{id}/thumbnail?size=256"))
        .acting_as(&account)
        .await;
    thumbnail
        .assert_ok()
        .assert_header("content-type", "image/webp");
    let cached = std::fs::read_dir(account_thumbnail_dir(&app))
        .expect("thumbnail directory")
        .flatten()
        .flat_map(|shard| std::fs::read_dir(shard.path()).expect("shard").flatten())
        .next()
        .expect("a cached thumbnail");
    let decoded = image::open(cached.path()).expect("decode");
    assert_eq!((decoded.width(), decoded.height()), (256, 128));
    let etag = thumbnail.header("etag").expect("etag").to_owned();
    app.get(format!("/files/{id}/thumbnail?size=256"))
        .acting_as(&account)
        .header("if-none-match", etag)
        .await
        .assert_status(304);
}

fn account_thumbnail_dir(app: &Application) -> std::path::PathBuf {
    app.config()
        .section::<app::config::CloudConfig>()
        .data_dir
        .join("thumbnails")
}

#[laravel::test(app = support::app)]
async fn names_nextcloud_forbids_are_refused_in_any_case(app: Application) {
    let account = support::member(&app, "alice", false).await;

    for name in [".htaccess", ".HtAccess", "movie.part", "movie.FILEPART"] {
        upload(&app, &account, name, b"x".to_vec(), "")
            .await
            .assert_unprocessable()
            .assert_json(json!({"code": "name_forbidden", "field": "name"}));
    }
    upload(&app, &account, "part.txt", b"x".to_vec(), "")
        .await
        .assert_created();
}

#[laravel::test(app = support::app)]
async fn missing_fields_answer_with_stable_codes_instead_of_english_text(app: Application) {
    let account = support::member(&app, "alice", false).await;

    app.post("/files/actions")
        .acting_as(&account)
        .from("/files")
        .form([("action", "trash")])
        .await
        .assert_invalid_messages(&[("ids", "required")]);
}

#[laravel::test(app = support::app)]
async fn pdf_text_and_markdown_files_get_thumbnails(app: Application) {
    helpers::require_renderer();
    let account = support::member(&app, "alice", false).await;
    let pdf = app::support::render::pdf_from_text(b"Quarterly report");
    let cases: [(&str, Vec<u8>); 3] = [
        ("report.pdf", pdf),
        ("readme.md", b"# Readme\n\nSome words".to_vec()),
        ("notes.txt", b"plain notes".to_vec()),
    ];

    for (name, body) in cases {
        let created = upload(&app, &account, name, body, "").await;
        created
            .assert_created()
            .assert_json(json!({"hasThumbnail": true}));
        let id = created.json()["id"].as_i64().expect("id");

        app.get(format!("/files/{id}/thumbnail?size=256"))
            .acting_as(&account)
            .await
            .assert_ok()
            .assert_header("content-type", "image/webp");
    }
    let id = upload(&app, &account, "data.csv", b"a,b".to_vec(), "")
        .await
        .json()["id"]
        .as_i64()
        .expect("id");
    app.get(format!("/files/{id}/thumbnail"))
        .acting_as(&account)
        .await
        .assert_not_found();
}

async fn suggested(
    app: &Application,
    account: &app::support::Account,
    extra: &str,
) -> (u16, Vec<String>) {
    let response = app
        .get(format!("/files/suggest?q=pick{extra}"))
        .acting_as(account)
        .header("accept", "application/json")
        .await;
    let body: serde_json::Value = serde_json::from_str(&response.text()).unwrap_or_default();
    let mut names: Vec<String> = body["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["name"].as_str().map(str::to_owned))
        .collect();
    names.sort();
    (response.status().as_u16(), names)
}

async fn untyped(app: &Application, account: &app::support::Account, extra: &str) -> Vec<String> {
    let response = app
        .get(format!("/files/suggest{extra}"))
        .acting_as(account)
        .header("accept", "application/json")
        .await;
    let body: serde_json::Value = serde_json::from_str(&response.text()).unwrap_or_default();
    body["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["name"].as_str().map(str::to_owned))
        .collect()
}

async fn pickable(app: &Application) -> app::support::Account {
    let account = support::member(app, "alice", false).await;
    for name in ["pick.txt", "pick.png", "pick.pdf"] {
        upload(app, &account, name, b"x".to_vec(), "")
            .await
            .assert_created();
    }
    let parent = root_of(app, account.user.id).await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .files()
        .create_dir(account.user.id, parent, "pick folder")
        .await
        .expect("folder");
    account
}

#[laravel::test(app = support::app)]
async fn suggestions_are_narrowed_to_what_a_picker_asks_for(app: Application) {
    let account = pickable(&app).await;
    let narrowed: [(&str, &[&str]); 3] = [
        ("&kind=folder", &["pick folder"]),
        ("&kind=file&accept=image/*", &["pick.png"]),
        (
            "&accept=text/plain,application/pdf",
            &["pick folder", "pick.pdf", "pick.txt"],
        ),
    ];
    for (extra, expected) in narrowed {
        assert_eq!(
            suggested(&app, &account, extra).await.1,
            expected,
            "{extra}"
        );
    }
    assert_eq!(suggested(&app, &account, "").await.1.len(), 4);
}

#[laravel::test(app = support::app)]
async fn a_picker_shows_the_last_used_ones_and_refuses_what_it_does_not_know(app: Application) {
    let account = pickable(&app).await;
    assert_eq!(
        untyped(&app, &account, "?kind=folder").await,
        ["pick folder"]
    );
    assert_eq!(untyped(&app, &account, "?kind=file").await.len(), 3);
    assert!(untyped(&app, &account, "").await.is_empty());
    for refused in ["&accept=*/*", "&kind=link"] {
        assert_eq!(suggested(&app, &account, refused).await.0, 422, "{refused}");
    }
}

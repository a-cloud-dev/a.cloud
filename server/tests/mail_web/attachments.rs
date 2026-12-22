use acloud_core::Cloud;
use acloud_core::files::Put;
use acloud_core::mail::Role;
use bytes::Bytes;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::{send_as, setup, stored};

async fn put_file(cloud: &Cloud, user: i64, name: &str, body: &str) -> i64 {
    let blob = cloud
        .files
        .blobs()
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(body.to_owned()))]),
            None,
        )
        .await
        .expect("blob");
    let root = cloud.files.root(user).await.expect("root");
    cloud
        .files
        .put(user, Put::new(root.node.id, name, blob))
        .await
        .expect("put")
        .entry
        .node
        .id
}

#[laravel::test(app = crate::support::app)]
async fn an_attachment_is_saved_to_the_files_in_a_folder_and_numbered_on_repeat(app: Application) {
    let s = setup(&app).await;
    let path = format!("/mail/messages/{}/{}/attachments/1/save", s.inbox, s.uid);
    let first = app.post(&path).acting_as(&s.alice).await;
    first.assert_status(201);
    assert_eq!(first.json()["name"], "report.pdf");
    assert_eq!(first.json()["folderName"], "Mail attachments");
    let second = app.post(&path).acting_as(&s.alice).await;
    assert_eq!(second.json()["name"], "report (2).pdf");
    let folder = first.json()["folderId"].as_i64().expect("folder");
    let inside = s
        .cloud
        .files
        .children(s.alice.user.id, folder)
        .await
        .expect("children");
    assert_eq!(inside.len(), 2);
    app.post(&path).acting_as(&s.bob).await.assert_not_found();
}

#[laravel::test(app = crate::support::app)]
async fn files_are_attached_by_id_and_only_the_own_files(app: Application) {
    let s = setup(&app).await;
    let mine = put_file(&s.cloud, s.alice.user.id, "notes.txt", "my notes").await;
    let theirs = put_file(&s.cloud, s.bob.user.id, "secret.txt", "bob only").await;
    let ok = send_as(
        &app,
        &s.alice,
        "alice@here.example",
        "bob@here.example",
        json!({ "fileIds": [mine] }),
    )
    .await;
    ok.assert_no_content();
    let received = stored(&s.cloud, s.bob.user.id, Role::Inbox).await;
    let raw = s.cloud.mail.raw(&received[0].blob).await.expect("raw");
    let text = String::from_utf8_lossy(&raw);
    assert!(text.contains("notes.txt"));
    let stolen = send_as(
        &app,
        &s.alice,
        "alice@here.example",
        "bob@here.example",
        json!({ "fileIds": [theirs] }),
    )
    .await;
    stolen.assert_not_found();
    assert_eq!(stored(&s.cloud, s.bob.user.id, Role::Inbox).await.len(), 1);
}

#[laravel::test(app = crate::support::app)]
async fn formatted_text_goes_out_as_html_with_a_plain_alternative_and_inline_pictures(
    app: Application,
) {
    let s = setup(&app).await;
    let picture = laravel::http::client::Attachment::from_data(
        vec![137, 80, 78, 71, 13, 10, 26, 10],
        "logo.png",
    );
    let form = [(
        "fields",
        crate::mail_web::world::fields(
            "alice@here.example",
            "bob@here.example",
            json!({ "body": "Hi **bold** ![logo](inline:1)" }),
        ),
    )];
    app.post("/mail/send")
        .acting_as(&s.alice)
        .attach("inline[]", picture)
        .form(form)
        .await
        .assert_no_content();
    let received = stored(&s.cloud, s.bob.user.id, Role::Inbox).await;
    let raw = String::from_utf8_lossy(&s.cloud.mail.raw(&received[0].blob).await.expect("raw"))
        .to_string();
    assert!(raw.contains("multipart/alternative") && raw.contains("text/html"));
    assert!(raw.contains("<strong>bold</strong>") && raw.contains("cid:inline1"));
    let page = app
        .get(format!("/mail?thread={}", received[0].thread_id))
        .acting_as(&s.bob)
        .await;
    let shown = page.text();
    assert!(shown.contains("?inline=1") && !shown.contains("cid:inline1"));
    let wrong = laravel::http::client::Attachment::from_data(b"<script>".to_vec(), "x.html");
    let bad = crate::mail_web::world::fields("alice@here.example", "bob@here.example", json!({}));
    app.post("/mail/send")
        .acting_as(&s.alice)
        .attach("inline[]", wrong)
        .header("Accept", "application/json")
        .form([("fields", bad)])
        .await
        .assert_status(422);
}

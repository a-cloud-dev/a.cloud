use crate::files::upload;
use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

async fn assert_has_thumbnail(
    app: &Application,
    owner: &app::support::Account,
    id: i64,
    expected: bool,
) {
    app.get(format!("/files/{id}"))
        .acting_as(owner)
        .header("accept", "application/json")
        .await
        .assert_json(json!({ "hasThumbnail": expected }));
}

#[laravel::test(app = support::app)]
async fn a_picture_from_an_app_is_shown_to_readers_of_the_file_until_it_changes(app: Application) {
    let owner = support::member(&app, "alice", false).await;
    let stranger = support::member(&app, "mallory", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let uploaded = upload(&app, &owner, "letter.docx", b"words".to_vec(), "").await;
    let answer: serde_json::Value = serde_json::from_str(&uploaded.text()).expect("an entry");
    let id = answer["id"].as_i64().expect("an id");
    let version = cloud
        .files()
        .find(owner.user.id, id)
        .await
        .expect("the file")
        .node
        .etag;
    let address = format!("/files/{id}/thumbnail?size=256&v={version}");
    app.get(address.clone())
        .acting_as(&owner)
        .await
        .assert_status(404);

    let previews = acloud_files::previews::Previews {
        small: b"small picture".to_vec(),
        large: b"large picture".to_vec(),
    };
    acloud_core::testing::history::keep_preview(&cloud, id, &version, &previews)
        .await
        .expect("kept");

    let shown = app.get(address.clone()).acting_as(&owner).await;
    shown
        .assert_ok()
        .assert_header("cache-control", "private, no-cache")
        .assert_header("content-type", "image/webp");
    let tag = shown.header("etag").expect("etag").to_owned();
    app.get(address.clone())
        .acting_as(&owner)
        .header("if-none-match", &tag)
        .await
        .assert_status(304);
    app.get(address.clone())
        .acting_as(&stranger)
        .header("if-none-match", &tag)
        .await
        .assert_status(404);
    assert_has_thumbnail(&app, &owner, id, true).await;

    upload(
        &app,
        &owner,
        "letter.docx",
        b"other words".to_vec(),
        "&onConflict=replace",
    )
    .await;
    app.get(address).acting_as(&owner).await.assert_status(404);
    assert_has_thumbnail(&app, &owner, id, false).await;
}

#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

async fn folder_with_files(app: &Application, user: i64, count: usize) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(user).await.expect("root");
    let folder = cloud
        .files()
        .create_dir(user, root.node.id, "many")
        .await
        .expect("folder");
    for index in 0..count {
        let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(
            format!("{index}"),
        ))]);
        let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
        cloud
            .files()
            .put(
                user,
                acloud_core::testing::filing::Put::new(
                    folder.node.id,
                    format!("file-{index:02}.txt"),
                    blob,
                ),
            )
            .await
            .expect("file");
    }

    folder.node.id
}

#[laravel::test(app = support::app)]
async fn a_folder_page_carries_totals_and_a_cursor_for_the_rest(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let folder = folder_with_files(&app, alice.user.id, 12).await;

    let first = app
        .get(format!("/files/folders/{folder}/children?limit=5"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    first.assert_ok();
    let page = first.json();
    assert_eq!(page["total"], 12);
    assert_eq!(page["folders"], 0);
    assert_eq!(page["entries"].as_array().expect("entries").len(), 5);
    let cursor = page["next"].as_str().expect("a cursor").to_owned();

    app.get(format!("/files/folders/{folder}?limit=20&after={cursor}"))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("entries.data.0.name", "file-05.txt");
}

#[laravel::test(app = support::app)]
async fn the_inertia_page_and_the_selection_follow_the_same_filters(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let folder = folder_with_files(&app, alice.user.id, 6).await;

    app.get(format!(
        "/files/folders/{folder}?sort=size&dir=desc&limit=2"
    ))
    .acting_as(&alice)
    .await
    .assert_inertia()
    .equals("entries.data.0.name", "file-00.txt")
    .equals("entries.total", 6);
    app.get(format!("/files/folders/{folder}?name=LE-03"))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("entries.data.0.name", "file-03.txt")
        .equals("entries.total", 1);
    let named = app
        .post(format!("/files/select?folderId={folder}&name=%20FILE-0%20"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    assert_eq!(named.json()["ids"].as_array().expect("ids").len(), 6);
    let selected = app
        .post(format!("/files/select?folderId={folder}&kind=image"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    selected.assert_ok();
    assert_eq!(selected.json()["ids"].as_array().expect("ids").len(), 0);
    let all = app
        .post(format!("/files/select?folderId={folder}"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    assert_eq!(all.json()["ids"].as_array().expect("ids").len(), 6);
    app.get(format!("/files/folders/{folder}?sort=weight"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
}

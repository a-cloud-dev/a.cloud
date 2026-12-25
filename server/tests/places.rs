#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

async fn report_in_docs(app: &Application, user: i64) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(user).await.expect("root");
    let docs = cloud
        .files
        .create_dir(user, root.node.id, "Docs")
        .await
        .expect("folder");
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from("x"))]);
    let blob = cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .expect("blob")
        .0;
    cloud
        .files
        .put(
            user,
            acloud_core::files::Put::new(docs.node.id, "annual report.txt", blob),
        )
        .await
        .expect("file");

    docs.node.id
}

#[laravel::test(app = support::app)]
async fn search_results_name_the_folder_and_can_be_filtered_by_place(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let docs = report_in_docs(&app, alice.user.id).await;

    app.get("/files/search?q=report")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("entries.0.place.kind", "folder")
        .equals("entries.0.place.name", "Docs")
        .equals("entries.0.place.id", docs);
    app.get(format!("/files/search?q=report&place={docs}"))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .has("entries.0");
    app.get("/files/search?q=report&place=shared")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .missing("entries.0");
}

#[laravel::test(app = support::app)]
async fn recent_files_and_the_shared_props_carry_place_and_start_page(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    report_in_docs(&app, alice.user.id).await;

    app.get("/files/recent")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("entries.0.place.name", "Docs")
        .equals("me.startPage", "home");
}

#[laravel::test(app = support::app)]
async fn a_search_place_that_is_not_understood_is_refused(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/files/search?q=x&place=somewhere")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
}

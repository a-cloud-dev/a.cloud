#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn guests_are_sent_to_setup_while_no_user_exists(app: Application) {
    app.get("/login").await.assert_redirect_to("/setup");
    app.get("/setup")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Setup");
}

#[laravel::test(app = support::app)]
async fn members_see_their_folder_with_shared_props(app: Application) {
    let account = support::member(&app, "alice", false).await;

    app.get("/files")
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_inertia()
        .component("files/Folder")
        .has("folder")
        .has("entries.data")
        .equals("me.username", "alice")
        .has("product");
}

async fn store(cloud: &acloud_core::Cloud, text: &'static str) -> acloud_files::blobs::StoredBlob {
    cloud
        .blobs
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(text))]),
            None,
            (),
        )
        .await
        .expect("blob")
        .0
}

#[laravel::test(app = support::app)]
async fn the_files_home_lists_folders_in_use_and_recent_and_shared_files(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let work = cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Work")
        .await
        .expect("folder");
    let blob = store(&cloud, "plan").await;
    cloud
        .files()
        .put(
            alice.user.id,
            acloud_core::testing::filing::Put::new(work.node.id, "plan.txt", blob),
        )
        .await
        .expect("file");
    let bob_root = cloud.files().root(bob.user.id).await.expect("root");
    let blob = store(&cloud, "gift").await;
    let gift = cloud
        .files()
        .put(
            bob.user.id,
            acloud_core::testing::filing::Put::new(bob_root.node.id, "gift.txt", blob),
        )
        .await
        .expect("file")
        .entry;
    cloud
        .shares
        .create(
            bob.user.id,
            gift.node.id,
            acloud_core::shares::NewGrantee::User(alice.user.id),
            acloud_core::shares::ShareTerms {
                permissions: acloud_core::files::Permissions::READ,
                expires_at: None,
                password: acloud_core::shares::PasswordChange::Keep,
            },
        )
        .await
        .expect("share");

    app.get("/files/home")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("files/Home")
        .equals("home.folders.0.name", "Work")
        .has("home.files.0.reason")
        .has("home.files.1.entry.name");
}

#[laravel::test(app = support::app)]
async fn the_home_page_names_the_person_who_last_edited_a_shared_file(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let work = cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Work")
        .await
        .expect("folder");
    cloud
        .shares
        .create(
            alice.user.id,
            work.node.id,
            acloud_core::shares::NewGrantee::User(bob.user.id),
            acloud_core::shares::ShareTerms {
                permissions: acloud_core::files::Permissions::EDITOR,
                expires_at: None,
                password: acloud_core::shares::PasswordChange::Keep,
            },
        )
        .await
        .expect("share");
    let blob = store(&cloud, "by bob").await;
    cloud
        .files()
        .put(
            bob.user.id,
            acloud_core::testing::filing::Put::new(work.node.id, "plan.txt", blob),
        )
        .await
        .expect("file");

    app.get("/files/home")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("home.files.0.reason", "modified_by_other")
        .equals("home.files.0.by.username", "bob")
        .equals("home.files.0.entry.modifiedBy.username", "bob");
}

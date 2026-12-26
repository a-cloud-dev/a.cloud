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
        .shares()
        .create(
            bob.user.id,
            gift.node.id,
            acloud_files::shares::Grantee::Person(alice.user.id),
            acloud_files::shares::Terms {
                permissions: acloud_files::Permissions::READ,
                expires_at: None,
                password: None,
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
        .shares()
        .create(
            alice.user.id,
            work.node.id,
            acloud_files::shares::Grantee::Person(bob.user.id),
            acloud_files::shares::Terms {
                permissions: acloud_files::Permissions::EDITOR,
                expires_at: None,
                password: None,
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

async fn write(cloud: &acloud_core::Cloud, person: i64, name: &'static str) -> i64 {
    let files = cloud.files();
    let root = files.root(person).await.expect("root").node.id;
    let blob = store(cloud, name).await;
    let put = acloud_core::testing::filing::Put::new(root, name, blob);
    let written = files.put(person, put).await;
    written.expect("file").entry.node.id
}

#[laravel::test(app = support::app)]
async fn the_home_page_says_why_a_file_is_suggested_newest_first(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await.user.id;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let person = alice.user.id;
    let gift = write(&cloud, bob, "gift.txt").await;
    let changed = write(&cloud, person, "changed.txt").await;
    write(&cloud, person, "made.txt").await;
    for (who, file, mtime) in [(bob, gift, 1_000), (person, changed, 2_000)] {
        let touched = cloud.files().set_mtime(who, file, mtime).await;
        touched.expect("time");
    }
    let terms = acloud_files::shares::Terms {
        permissions: acloud_files::Permissions::READ,
        expires_at: None,
        password: None,
    };
    let to = acloud_files::shares::Grantee::Person(person);
    let shared = cloud.shares().create(bob, gift, to, terms).await;
    shared.expect("share");

    app.get("/files/home")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("home.files.0.entry.name", "made.txt")
        .equals("home.files.0.reason", "created_by_me")
        .equals("home.files.1.entry.name", "changed.txt")
        .equals("home.files.1.reason", "modified_by_me")
        .equals("home.files.1.at", 2_000)
        .equals("home.files.2.entry.name", "gift.txt")
        .equals("home.files.2.reason", "shared_with_me")
        .equals("home.files.2.by.username", "bob")
        .missing("home.files.3");
}

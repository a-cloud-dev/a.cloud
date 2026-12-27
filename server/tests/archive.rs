#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
use app::support::archive;
use futures_util::StreamExt;
use laravel::testing::prelude::*;

async fn put(cloud: &Cloud, user: i64, parent: i64, name: &str, text: &'static str) -> i64 {
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(text))]);
    let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
    cloud
        .files()
        .put(
            user,
            acloud_core::testing::filing::Put::new(parent, name, blob),
        )
        .await
        .expect("file")
        .entry
        .node
        .id
}

#[laravel::test(app = support::app)]
async fn files_and_folders_download_as_one_zip(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let folder = cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Docs")
        .await
        .expect("folder");
    let inner = put(&cloud, alice.user.id, folder.node.id, "inner.txt", "inside").await;
    let top = put(&cloud, alice.user.id, root.node.id, "top.txt", "outside").await;

    let response = app
        .get(format!("/files/archive?ids={},{top}", folder.node.id))
        .acting_as(&alice)
        .await;
    response.assert_ok();
    let body = response.text();
    assert!(body.starts_with("PK"));
    for expected in ["Docs/inner.txt", "top.txt", "inside", "outside"] {
        assert!(body.contains(expected), "{expected} is missing");
    }
    assert_ne!(inner, top);
}

#[laravel::test(app = support::app)]
async fn nobody_downloads_another_persons_files_as_a_zip(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let secret = put(&cloud, alice.user.id, root.node.id, "secret.txt", "private").await;

    app.request(
        laravel::http::Method::HEAD,
        format!("/files/archive?ids={secret}"),
    )
    .acting_as(&alice)
    .await
    .assert_ok();
    app.get(format!("/files/archive?ids={secret}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get("/files/archive?ids=abc")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
}

#[laravel::test(app = support::app)]
async fn a_zip_names_the_files_it_leaves_out_because_they_may_not_be_read(app: Application) {
    let alice = support::member(&app, "alice", true).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let theirs = cloud.files().root(alice.user.id).await.expect("root");
    let own = cloud.files().root(bob.user.id).await.expect("root");
    let secret = put(&cloud, alice.user.id, theirs.node.id, "a.txt", "private").await;
    let mine = put(&cloud, bob.user.id, own.node.id, "b.txt", "my words").await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let to_bob = Grantee::Person(bob.user.id);
    let shares = cloud.shares();
    let shared = shares.create(alice.user.id, secret, to_bob, terms);
    shared.await.expect("share");
    let rule = RuleFields {
        name: "Only managers read".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::RoleBelow("full".to_owned()),
        enabled: true,
    };
    let made = cloud.iam.create_rule(&cloud.by(alice.user.id), &rule).await;
    made.expect("rule");

    let both = app
        .get(format!("/files/archive?ids={secret},{mine}"))
        .acting_as(&bob)
        .await;
    both.assert_ok();
    let zip = both.text();
    assert!(zip.contains("my words") && !zip.contains("private"));
    assert!(zip.contains("Not included.txt") && zip.contains("a.txt"));
    app.get(format!("/files/archive?ids={secret}"))
        .acting_as(&bob)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn a_right_taken_away_in_the_middle_ends_with_the_next_file(app: Application) {
    let alice = support::member(&app, "alice", true).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud
        .files()
        .root(alice.user.id)
        .await
        .expect("root")
        .node
        .id;
    let long: &'static str = "first".repeat(100_000).leak();
    let mut ids = Vec::new();
    let mut shares = Vec::new();
    for (name, text) in [("a.txt", long), ("b.txt", "second words")] {
        let id = put(&cloud, alice.user.id, root, name, text).await;
        let terms = Terms {
            permissions: Permissions::READ,
            expires_at: None,
            password: None,
        };
        let to_bob = Grantee::Person(bob.user.id);
        let shared = cloud
            .shares()
            .create(alice.user.id, id, to_bob, terms)
            .await;
        shares.push(shared.expect("share").id);
        ids.push(id);
    }
    let plan = archive::plan(&cloud, bob.user.id, &ids).await;
    let mut parts = Box::pin(archive::stream(
        &cloud,
        bob.user.id,
        cloud.transfers.share(Some(bob.user.id), ""),
        plan.expect("a plan"),
    ));
    let mut zip = parts
        .next()
        .await
        .expect("a start")
        .expect("bytes")
        .to_vec();

    let ended = cloud.shares().delete(alice.user.id, shares[1]).await;
    ended.expect("no share any more");
    while let Some(part) = parts.next().await {
        zip.extend(part.expect("bytes"));
    }

    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("a whole archive");
    let names: Vec<String> = zip
        .file_names()
        .map(|name| name.expect("a name").into_owned())
        .collect();
    assert_eq!(names, ["a.txt", "Not included.txt"]);
    let mut note = String::new();
    let mut left_out = zip.by_name("Not included.txt").expect("a note");
    std::io::Read::read_to_string(&mut left_out, &mut note).expect("text");
    assert!(note.contains("b.txt"));
}

async fn deep_chain(cloud: &Cloud, user: i64, depth: usize) -> (i64, i64) {
    let mut parent = cloud.files().root(user).await.expect("root").node.id;
    let mut top = parent;
    for level in 0..depth {
        let made = cloud
            .files()
            .create_dir(user, parent, &"d".repeat(250))
            .await;
        parent = made.expect("folder").node.id;
        if level == 0 {
            top = parent;
        }
    }
    (top, parent)
}

#[laravel::test(app = support::app)]
async fn many_files_below_a_deep_chain_of_long_names_are_too_much_for_one_zip(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let (top, bottom) = deep_chain(&cloud, alice.user.id, 40).await;
    for number in 0..900 {
        let name = format!("{number}.txt");
        put(&cloud, alice.user.id, bottom, &name, "words").await;
        if number == 99 {
            let fits = archive::plan(&cloud, alice.user.id, &[top]).await;
            assert!(fits.is_ok());
        }
    }

    let refused = archive::plan(&cloud, alice.user.id, &[top]).await;
    assert!(refused.is_err());

    let asked = app
        .request(
            laravel::http::Method::HEAD,
            format!("/files/archive?ids={top}"),
        )
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    asked.assert_unprocessable();
}

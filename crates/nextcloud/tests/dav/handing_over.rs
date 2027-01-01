use acloud_core::iam::By;
use acloud_core::testing::leaving::hand_all_but_arrive;
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, basic, count, files};

const WRAPPER: &str = "Files%20of%20bob%20display%20(bob)";
const TRASH: &str = "/remote.php/dav/trashbin/alice/trash/";
const NAMES: &str = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:displayname/></d:prop></d:propfind>"#;
const SEARCH: &str = r#"<d:searchrequest xmlns:d="DAV:"><d:basicsearch><d:select><d:prop><d:displayname/></d:prop></d:select>
    <d:from><d:scope><d:href>/files/alice</d:href><d:depth>infinity</d:depth></d:scope></d:from>
    <d:where><d:like><d:prop><d:displayname/></d:prop><d:literal>%note%</d:literal></d:like></d:where>
    <d:limit><d:nresults>20</d:nresults></d:limit></d:basicsearch></d:searchrequest>"#;
const SYNCED: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><d:getetag/><oc:fileid/><oc:permissions/><oc:owner-id/><oc:size/></d:prop></d:propfind>"#;
const PATCH: &str = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:set><d:prop><oc:favorite>1</oc:favorite></d:prop></d:set></d:propertyupdate>"#;
const LOCK: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockinfo>"#;

async fn bob_has_docs(harness: &Harness) -> i64 {
    let (bob, secret) = harness.second_user("bob").await;
    let auth = basic("bob", &secret);
    for (method, path, body) in [
        ("MKCOL", "docs", ""),
        ("PUT", "docs/note.txt", "first"),
        ("PUT", "docs/gone.txt", "bye"),
        ("DELETE", "docs/gone.txt", ""),
    ] {
        let path = format!("/remote.php/dav/files/bob/{path}");
        let done = harness
            .send_with(Some(&auth), method, &path, &[], body)
            .await;
        assert!(done.status.is_success(), "{method} {path}: {}", done.status);
    }
    bob.id
}

async fn bob_leaves_to_alice(harness: &Harness, bob: i64) {
    let to_alice = Fate::ToUser(harness.user.id);
    let users = &harness.cloud.users;
    let begun = users.begin_hand_over(&By::System("test"), bob, to_alice);
    begun.await.unwrap();
}

async fn bob_shares_docs_with_alice(harness: &Harness, bob: i64) {
    let cloud = &harness.cloud;
    let docs = cloud.files().resolve(bob, &["docs".to_owned()]).await;
    let terms = Terms {
        permissions: Permissions::EDITOR,
        expires_at: None,
        password: None,
    };
    let alice = Grantee::Person(harness.user.id);
    let shares = cloud.shares();
    let shared = shares.create(bob, docs.unwrap().node.id, alice, terms);
    shared.await.unwrap();
}

async fn changes_nothing(harness: &Harness, path: &str) {
    let out = files("mine.txt");
    let to = [("destination", out.as_str())];
    for (method, headers, body) in [
        ("GET", [].as_slice(), ""),
        ("PUT", &[], "changed"),
        ("DELETE", &[], ""),
        ("MOVE", &to, ""),
        ("COPY", &to, ""),
        ("PROPPATCH", &[], PATCH),
        ("LOCK", &[], LOCK),
        ("PROPFIND", &[("depth", "0")], NAMES),
    ] {
        let reply = harness.send(method, &files(path), headers, body).await;
        assert!(
            reply.status.is_client_error(),
            "{method} {path}: {}",
            reply.status
        );
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_client_of_the_receiver_reaches_no_file_before_the_end(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let bob = bob_has_docs(&harness).await;
    bob_leaves_to_alice(&harness, bob).await;
    let inside = format!("{WRAPPER}/docs/note.txt");

    let cloud = &harness.cloud;
    hand_all_but_arrive(cloud, bob).await.unwrap();

    for path in ["docs/note.txt", &inside] {
        changes_nothing(&harness, path).await;
    }
    for path in [files(""), TRASH.to_owned()] {
        let listed = harness.propfind(&path, "infinity", NAMES).await.text();
        for name in ["docs", "note", "gone", "bob"] {
            assert!(!listed.contains(name), "{path} shows {name}: {listed}");
        }
    }
    let found = harness
        .send("SEARCH", "/remote.php/dav/", &[], SEARCH)
        .await;
    assert_eq!(found.status, StatusCode::MULTI_STATUS);
    assert_eq!(count(&found.text(), "<d:response>"), 0);

    let steps = harness.cloud.users.steps();
    steps.finish(bob).await.unwrap();
    assert_eq!(harness.get_text(&files(&inside)).await, "first");
    let trash = harness.propfind(TRASH, "1", NAMES).await.text();
    assert_eq!(count(&trash, "<d:response>"), 2);
}

async fn synced(harness: &Harness) -> String {
    let listed = harness.propfind(&files("docs/"), "1", SYNCED).await;
    assert_eq!(listed.status, StatusCode::MULTI_STATUS);
    listed.text()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_client_of_the_receiver_keeps_what_was_shared_with_them_until_the_end(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let bob = bob_has_docs(&harness).await;
    bob_shares_docs_with_alice(&harness, bob).await;
    let before = synced(&harness).await;
    assert!(before.contains("note.txt"), "{before}");

    bob_leaves_to_alice(&harness, bob).await;
    assert_eq!(synced(&harness).await, before);
    hand_all_but_arrive(&harness.cloud, bob).await.unwrap();

    let note = files("docs/note.txt");
    assert_eq!(harness.get_text(&note).await, "first");
    let now = synced(&harness).await;
    assert_eq!(count(&now, "<d:response>"), 2);
    for kept in [
        "<oc:fileid>",
        "<oc:permissions>",
        "<oc:owner-id>",
        "<oc:size>",
    ] {
        let values = |text: &str| -> Vec<String> {
            let parts = text.split(kept).skip(1);
            parts
                .map(|one| one.split('<').next().unwrap().to_owned())
                .collect()
        };
        assert_eq!(values(&now), values(&before), "{kept}");
    }
    let written = harness.send("PUT", &note, &[], "by alice").await;
    assert!(written.status.is_success(), "{}", written.status);
    assert_eq!(harness.get_text(&note).await, "by alice");

    harness.cloud.users.steps().finish(bob).await.unwrap();
    let inside = files(&format!("{WRAPPER}/docs/note.txt"));
    assert_eq!(harness.get_text(&inside).await, "by alice");
    let gone = harness.send("GET", &note, &[], "").await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
}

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
const PATCH: &str = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:set><d:prop><oc:favorite>1</oc:favorite></d:prop></d:set></d:propertyupdate>"#;
const LOCK: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockinfo>"#;

async fn bob_leaves_to_alice(harness: &Harness) -> i64 {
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
    let cloud = &harness.cloud;
    let docs = cloud.files().resolve(bob.id, &["docs".to_owned()]).await;
    let terms = Terms {
        permissions: Permissions::ALL,
        expires_at: None,
        password: None,
    };
    let alice = Grantee::Person(harness.user.id);
    let shares = cloud.shares();
    let shared = shares.create(bob.id, docs.unwrap().node.id, alice, terms);
    shared.await.unwrap();
    assert_eq!(harness.get_text(&files("docs/note.txt")).await, "first");
    let to_alice = Fate::ToUser(harness.user.id);
    let begun = cloud
        .users
        .begin_hand_over(&By::System("test"), bob.id, to_alice);
    begun.await.unwrap();
    bob.id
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
    let bob = bob_leaves_to_alice(&harness).await;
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

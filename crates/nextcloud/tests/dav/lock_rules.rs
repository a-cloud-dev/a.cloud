use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::locks::unlock;
use acloud_core::users::UserUpdate;
use acloud_files::Permissions;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, files};

pub(super) const EXCLUSIVE: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype><d:owner><d:href>mailto:holder@example.org</d:href></d:owner></d:lockinfo>"#;
const DISCOVERY: &str =
    r#"<d:propfind xmlns:d="DAV:"><d:prop><d:lockdiscovery/></d:prop></d:propfind>"#;

pub(super) struct Team {
    pub(super) harness: Harness,
    pub(super) bob: (i64, String),
    pub(super) carol: (i64, String),
    pub(super) dave: (i64, String),
    pub(super) folder: i64,
    pub(super) doc: i64,
}

pub(super) async fn team(pool: PgPool) -> Team {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("team"), &[], "").await;
    harness.put("team/doc.txt", "v1").await;
    let folder = harness
        .cloud
        .files()
        .resolve(harness.user.id, &["team".to_owned()])
        .await
        .unwrap()
        .node
        .id;
    let doc = harness
        .cloud
        .files()
        .resolve(harness.user.id, &["team".to_owned(), "doc.txt".to_owned()])
        .await
        .unwrap()
        .node
        .id;
    let mut members = Vec::new();
    for (name, permissions) in [
        ("bob", Permissions::EDITOR),
        ("carol", Permissions::READ),
        ("dave", Permissions::ALL),
    ] {
        let (user, secret) = harness.second_user(name).await;
        let terms = ShareTerms {
            permissions,
            expires_at: None,
            password: PasswordChange::Keep,
        };
        harness
            .cloud
            .shares
            .create(harness.user.id, folder, NewGrantee::User(user.id), terms)
            .await
            .unwrap();
        members.push((user.id, secret));
    }
    let dave = members.pop().unwrap();
    let carol = members.pop().unwrap();
    let bob = members.pop().unwrap();
    Team {
        harness,
        bob,
        carol,
        dave,
        folder,
        doc,
    }
}

pub(super) fn path(user: &str, rest: &str) -> String {
    format!("/remote.php/dav/files/{user}/{rest}")
}

pub(super) fn token_of(reply: &crate::common::Reply) -> String {
    reply
        .header("lock-token")
        .trim_matches(['<', '>'])
        .to_owned()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn only_the_holder_sees_the_token_everybody_else_sees_the_lock(pool: PgPool) {
    let team = team(pool).await;
    let h = &team.harness;
    let lock = h.send("LOCK", &files("team/doc.txt"), &[], EXCLUSIVE).await;
    let token = token_of(&lock);
    let own = h
        .propfind(&files("team/doc.txt"), "0", DISCOVERY)
        .await
        .text();
    assert!(own.contains(&token), "the holder sees the token");
    for (login, secret) in [("carol", &team.carol.1), ("bob", &team.bob.1)] {
        let seen = h
            .send_as(
                login,
                secret,
                "PROPFIND",
                &path(login, "team/doc.txt"),
                &[("depth", "0")],
                DISCOVERY,
            )
            .await
            .text();
        assert!(
            seen.contains("<d:activelock>"),
            "{login} sees that the file is locked"
        );
        assert!(
            seen.contains("mailto:holder@example.org"),
            "{login} sees the owner"
        );
        assert!(
            !seen.contains("opaquelocktoken") && !seen.contains("locktoken"),
            "{login} must not see the token: {seen}"
        );
    }
    let listing = h
        .send_as(
            "carol",
            &team.carol.1,
            "PROPFIND",
            &path("carol", "team"),
            &[("depth", "1")],
            DISCOVERY,
        )
        .await
        .text();
    assert!(listing.contains("<d:activelock>") && !listing.contains("opaquelocktoken"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn unlocking_needs_the_holder_the_file_owner_a_manager_or_an_administrator(pool: PgPool) {
    let team = team(pool).await;
    let h = &team.harness;
    let bob_url = path("bob", "team/doc.txt");
    let relock = || h.send_as("bob", &team.bob.1, "LOCK", &bob_url, &[], EXCLUSIVE);
    let token = token_of(&relock().await);
    let leaked = format!("<{token}>");
    let carol_url = path("carol", "team/doc.txt");
    let viewer = h
        .send_as(
            "carol",
            &team.carol.1,
            "UNLOCK",
            &carol_url,
            &[("lock-token", &leaked)],
            "",
        )
        .await;
    assert_eq!(
        viewer.status,
        StatusCode::FORBIDDEN,
        "a viewer cannot unlock, even with the token"
    );
    assert_eq!(
        h.put("team/doc.txt", "x").await.status,
        StatusCode::NO_CONTENT,
        "the file owner is not held up by the editor's lock"
    );

    let dave_url = path("dave", "team/doc.txt");
    let manager = h
        .send_as(
            "dave",
            &team.dave.1,
            "UNLOCK",
            &dave_url,
            &[("lock-token", "<opaquelocktoken:guess>")],
            "",
        )
        .await;
    assert_eq!(
        manager.status,
        StatusCode::CONFLICT,
        "a token that names no lock releases nothing"
    );
    assert!(
        unlock(&h.cloud, team.dave.0, team.doc).await.unwrap(),
        "a manager breaks the lock deliberately"
    );
    let again = token_of(&relock().await);
    let owner = h
        .send(
            "UNLOCK",
            &files("team/doc.txt"),
            &[("lock-token", "<opaquelocktoken:guess>")],
            "",
        )
        .await;
    assert_eq!(
        owner.status,
        StatusCode::CONFLICT,
        "a token that names no lock releases nothing"
    );
    assert!(
        unlock(&h.cloud, h.user.id, team.doc).await.unwrap(),
        "the owner of the file breaks the lock deliberately"
    );
    assert_eq!(
        h.send_as(
            "bob",
            &team.bob.1,
            "UNLOCK",
            &bob_url,
            &[("lock-token", &format!("<{again}>"))],
            ""
        )
        .await
        .status,
        StatusCode::CONFLICT
    );

    let third = token_of(&relock().await);
    let own = h
        .send_as(
            "bob",
            &team.bob.1,
            "UNLOCK",
            &bob_url,
            &[("lock-token", &format!("<{third}>"))],
            "",
        )
        .await;
    assert_eq!(
        own.status,
        StatusCode::NO_CONTENT,
        "the holder unlocks with the token"
    );
    let stranger = h
        .send_as(
            "carol",
            &team.carol.1,
            "UNLOCK",
            &carol_url,
            &[("lock-token", "<opaquelocktoken:guess>")],
            "",
        )
        .await;
    assert_eq!(
        stranger.status,
        StatusCode::CONFLICT,
        "nothing to unlock is a conflict, not a permission error"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_administrator_breaks_locks_through_the_core(pool: PgPool) {
    let team = team(pool).await;
    let h = &team.harness;
    h.send_as(
        "bob",
        &team.bob.1,
        "LOCK",
        &path("bob", "team/doc.txt"),
        &[],
        EXCLUSIVE,
    )
    .await;
    let (root, _) = h.second_user("root").await;
    let make_admin = UserUpdate {
        display_name: "root".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: None,
    };
    h.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), root.id, &make_admin)
        .await
        .unwrap();
    assert!(!unlock(&h.cloud, team.carol.0, team.doc).await.unwrap());
    assert!(unlock(&h.cloud, root.id, team.doc).await.unwrap());
    assert!(!unlock(&h.cloud, root.id, team.doc).await.unwrap());
}

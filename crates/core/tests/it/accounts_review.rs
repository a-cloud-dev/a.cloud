use acloud_files::shares::{Grantee, Terms};
use acloud_files::uploads::{Space, Upload};
use std::time::Duration;

use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::users::UserUpdate;
use acloud_files::Permissions;
use bytes::Bytes;
use sqlx::PgPool;

use crate::common::*;

fn body(size: usize) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> + Send {
    futures_util::stream::iter([Ok(Bytes::from(vec![0_u8; size]))])
}

#[sqlx::test]
async fn revocations_reach_other_processes_within_moments(db: PgPool) {
    let w1 = world(db.clone());
    let dir2 = tempfile::tempdir().unwrap();
    let other = user(&w1, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(other)
        .execute(&db)
        .await
        .unwrap();
    let c2 = Cloud::with_pool(db.clone(), dir2.path()).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let id = user(&w1, "alice").await;
    let (_, secret) = w1.cloud.tokens.issue(id, "dev").await.unwrap();
    assert!(
        c2.tokens
            .authenticate("alice", &secret, "ip1")
            .await
            .is_ok()
    );
    assert!(
        c2.tokens
            .authenticate("alice", "correct horse battery", "ip1")
            .await
            .is_ok()
    );

    let update = UserUpdate {
        display_name: "a".into(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    w1.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), id, &update)
        .await
        .unwrap();
    let mut remaining = 40;
    loop {
        let token = c2.tokens.authenticate("alice", &secret, "ip1").await;
        let password = c2
            .tokens
            .authenticate("alice", "correct horse battery", "ip1")
            .await;
        if token.is_err() && password.is_err() {
            break;
        }
        remaining -= 1;
        assert!(
            remaining > 0,
            "the other process kept serving a disabled user"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[sqlx::test]
async fn revoked_tokens_stop_working_in_other_processes(db: PgPool) {
    let w1 = world(db.clone());
    let dir2 = tempfile::tempdir().unwrap();
    let c2 = Cloud::with_pool(db.clone(), dir2.path()).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let id = user(&w1, "alice").await;
    let (token, secret) = w1.cloud.tokens.issue(id, "dev").await.unwrap();
    assert!(
        c2.tokens
            .authenticate("alice", &secret, "ip1")
            .await
            .is_ok()
    );
    w1.cloud.tokens.revoke(id, token.id).await.unwrap();
    let mut remaining = 40;
    while c2
        .tokens
        .authenticate("alice", &secret, "ip1")
        .await
        .is_ok()
    {
        remaining -= 1;
        assert!(remaining > 0);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[sqlx::test]
async fn parallel_guesses_are_reserved_atomically_and_keys_cover_username_and_email(db: PgPool) {
    let w = world(db);
    let id = user(&w, "alice").await;
    sqlx::query(
        "UPDATE users SET email = 'alice@example.org', email_confirmed = TRUE WHERE id = $1",
    )
    .bind(id)
    .execute(&w.db)
    .await
    .unwrap();
    let mut tasks = Vec::new();
    for index in 0..60 {
        let tokens = w.cloud.tokens.clone();
        let login = if index % 2 == 0 {
            "alice"
        } else {
            "ALICE@example.org"
        };
        tasks.push(tokio::spawn(async move {
            tokens
                .authenticate(login, &format!("wrong password {index}"), "ip1")
                .await
                .err()
        }));
    }
    let mut unauthorized = 0;
    let mut throttled = 0;
    for task in tasks {
        match task.await.unwrap() {
            Some(Error::Unauthorized) => unauthorized += 1,
            Some(Error::Throttled) => throttled += 1,
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(unauthorized, 10);
    assert_eq!(throttled, 50);
    assert!(matches!(
        w.cloud
            .tokens
            .authenticate("alice", "correct horse battery", "ip1")
            .await,
        Err(Error::Throttled)
    ));
    assert!(
        w.cloud
            .tokens
            .authenticate("alice", "correct horse battery", "ip2")
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn parallel_logins_with_a_valid_password_are_not_throttled(db: PgPool) {
    let w = world(db);
    user(&w, "alice").await;
    let mut tasks = Vec::new();
    for _ in 0..30 {
        let tokens = w.cloud.tokens.clone();
        tasks.push(tokio::spawn(async move {
            tokens
                .authenticate("alice", "correct horse battery", "ip1")
                .await
                .map(|_| ())
        }));
    }
    for task in tasks {
        task.await.unwrap().unwrap();
    }
}

#[sqlx::test]
async fn link_password_guesses_share_their_counter_through_the_database(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    let shared = dir(&w, a, root, "shared").await.node.id;
    let share = w
        .cloud
        .shares()
        .create(
            a,
            shared,
            Grantee::Link,
            Terms {
                permissions: Permissions::READ,
                expires_at: None,
                password: None,
            },
        )
        .await
        .unwrap();
    let acloud_files::shares::SharedWith::Link { token, .. } = share.with else {
        unreachable!()
    };
    sqlx::query("UPDATE shares SET password = $1")
        .bind(bcrypt::hash("link-password-1", 4).unwrap())
        .execute(&w.db)
        .await
        .unwrap();
    let mut tasks = Vec::new();
    for _ in 0..30 {
        let shares = w.cloud.shares();
        let token = token.clone();
        tasks.push(tokio::spawn(async move {
            shares
                .verify_link_password(&token, "wrong", "ip1")
                .await
                .err()
        }));
    }
    let mut unauthorized = 0;
    for task in tasks {
        if matches!(task.await.unwrap(), Some(Error::Unauthorized)) {
            unauthorized += 1;
        }
    }
    assert_eq!(unauthorized, 10);
    assert!(
        w.cloud
            .shares()
            .verify_link_password(&token, "link-password-1", "ip2")
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn a_late_rehash_cannot_resurrect_an_old_password(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let old: String = sqlx::query_scalar("SELECT password FROM users WHERE id = $1")
        .bind(a)
        .fetch_one(&w.db)
        .await
        .unwrap();
    w.cloud
        .users
        .change_password(
            a,
            "a brand new password".into(),
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        )
        .await
        .unwrap();
    let applied = w
        .cloud
        .users
        .set_password_hash(a, &old, &old)
        .await
        .unwrap();
    assert!(!applied);
    assert!(
        w.cloud
            .users
            .verify_password("a", "correct horse battery")
            .await
            .is_err()
    );
    assert!(
        w.cloud
            .users
            .verify_password("a", "a brand new password")
            .await
            .is_ok()
    );
    let current: String = sqlx::query_scalar("SELECT password FROM users WHERE id = $1")
        .bind(a)
        .fetch_one(&w.db)
        .await
        .unwrap();
    let rehash = bcrypt::hash("a brand new password", 4).unwrap();
    assert!(
        w.cloud
            .users
            .set_password_hash(a, &current, &rehash)
            .await
            .unwrap()
    );
}

#[sqlx::test]
async fn expired_shares_do_not_block_new_ones_and_get_cleaned_up(db: PgPool) {
    let w = world(db);
    let (a, b) = (user(&w, "a").await, user(&w, "b").await);
    let root = root_id(&w, a).await;
    let d = dir(&w, a, root, "d").await.node.id;
    let first = share_with(&w, a, d, b, Permissions::READ).await;
    sqlx::query("UPDATE shares SET expires_at = 1 WHERE id = $1")
        .bind(first.id)
        .execute(&w.db)
        .await
        .unwrap();
    let again = share_with(&w, a, d, b, Permissions::EDITOR).await;
    assert_ne!(again.id, first.id);
    assert_eq!(
        w.cloud.files().find(b, d).await.unwrap().permissions,
        Permissions::EDITOR
    );
    sqlx::query("UPDATE shares SET expires_at = 1 WHERE id = $1")
        .bind(again.id)
        .execute(&w.db)
        .await
        .unwrap();
    assert_eq!(w.cloud.shares().sweep_expired().await.unwrap(), 1);
}

#[sqlx::test]
async fn the_root_etag_of_a_receiver_follows_shares_and_edits_inside_them(db: PgPool) {
    let w = world(db);
    let (a, b) = (user(&w, "a").await, user(&w, "b").await);
    let (root_a, root_b) = (root_id(&w, a).await, root_id(&w, b).await);
    let f = dir(&w, a, root_a, "f").await.node.id;
    let e0 = etag(&w, b, root_b).await;
    assert_eq!(etag(&w, b, root_b).await, e0);
    let share = share_with(&w, a, f, b, Permissions::EDITOR).await;
    let e1 = etag(&w, b, root_b).await;
    assert_eq!(etag(&w, b, root_b).await, e1);
    file(&w, a, f, "new.txt", "hello").await;
    let e2 = etag(&w, b, root_b).await;
    file(&w, b, f, "mine.txt", "hello").await;
    let e3 = etag(&w, b, root_b).await;
    w.cloud
        .shares()
        .update(a, share.id, terms(Permissions::READ))
        .await
        .unwrap();
    let e4 = etag(&w, b, root_b).await;
    sqlx::query("UPDATE shares SET expires_at = 1")
        .execute(&w.db)
        .await
        .unwrap();
    let e5 = etag(&w, b, root_b).await;
    let all = [&e0, &e1, &e2, &e3, &e4];
    for (index, left) in all.iter().enumerate() {
        for right in &all[index + 1..] {
            assert_ne!(left, right);
        }
    }
    assert_eq!(e5, e0);
    assert_eq!(w.cloud.files().root(b).await.unwrap().node.etag, e5);
    assert_eq!(w.cloud.files().resolve(b, &[]).await.unwrap().node.etag, e5);
}

#[sqlx::test]
async fn chunk_bytes_count_across_all_uploads_of_a_user_and_open_uploads_are_capped(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    let mut accepted = 0;
    let within_100 = Space {
        limit: Some(100),
        declared: None,
    };
    for index in 0..10 {
        let name = format!("u{index}");
        up.begin(upload(7, &name)).await.unwrap();
        if up
            .put_chunk(upload(7, &name), "1", body(100), within_100)
            .await
            .is_ok()
        {
            accepted += 1;
        }
    }
    assert_eq!(accepted, 1);
    for index in 10..64 {
        up.begin(upload(7, &format!("u{index}"))).await.unwrap();
    }
    assert!(matches!(
        up.begin(upload(7, "one-too-many")).await,
        Err(Error::QuotaExceeded)
    ));
    up.begin(upload(8, "other-user")).await.unwrap();
}

fn upload(person: i64, name: &str) -> Upload<'_> {
    Upload { person, name }
}

async fn a_protected_link(w: &World) -> String {
    let a = user(w, "a").await;
    let root = root_id(w, a).await;
    let shared = dir(w, a, root, "shared").await.node.id;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let shares = w.cloud.shares();
    let share = shares
        .create(a, shared, Grantee::Link, terms)
        .await
        .unwrap();
    let acloud_files::shares::SharedWith::Link { token, .. } = share.with else {
        unreachable!()
    };
    set_link_password(w, "link-password-1").await;
    token
}

async fn set_link_password(w: &World, password: &str) {
    sqlx::query("UPDATE shares SET password = $1")
        .bind(bcrypt::hash(password, 4).unwrap())
        .execute(&w.db)
        .await
        .unwrap();
}

async fn guesses(w: &World, token: &str, network: u32, many: u32) -> usize {
    let mut heard = 0;
    for host in 0..many {
        let address = format!("2001:db8:0:{network}::{host}");
        let shares = w.cloud.shares();
        let answer = shares.verify_link_password(token, "wrong", &address).await;
        heard += usize::from(matches!(answer, Err(Error::Unauthorized)));
    }
    heard
}

async fn right_password(w: &World, token: &str, network: u32, password: &str) -> bool {
    let address = format!("2001:db8:0:{network}::fe");
    let shares = w.cloud.shares();
    shares
        .verify_link_password(token, password, &address)
        .await
        .is_ok()
}

async fn a_minute_passes(w: &World) {
    sqlx::query("DELETE FROM login_attempts WHERE key LIKE 'link|%' AND key NOT LIKE '%|*'")
        .execute(&w.db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn one_network_has_a_small_part_of_the_guesses_at_a_link(db: PgPool) {
    let w = world(db);
    let token = a_protected_link(&w).await;

    let mut heard = guesses(&w, &token, 1, 30).await;
    assert_eq!(heard, 10);
    for _ in 0..8 {
        a_minute_passes(&w).await;
        heard += guesses(&w, &token, 1, 10).await;
    }

    assert_eq!(heard, 50);
}

#[sqlx::test]
async fn a_link_whose_guesses_are_spent_still_hears_a_new_network(db: PgPool) {
    let w = world(db);
    let token = a_protected_link(&w).await;
    guesses(&w, &token, 1, 3).await;
    sqlx::query("UPDATE login_attempts SET attempts = 1000 WHERE key LIKE 'link|%|*'")
        .execute(&w.db)
        .await
        .unwrap();

    assert!(!right_password(&w, &token, 1, "link-password-1").await);
    assert_eq!(guesses(&w, &token, 2, 10).await, 3);
    assert!(right_password(&w, &token, 3, "link-password-1").await);

    set_link_password(&w, "link-password-2").await;
    assert_eq!(guesses(&w, &token, 4, 10).await, 10);
    assert!(right_password(&w, &token, 1, "link-password-2").await);
}

#[sqlx::test]
async fn ending_access_while_an_app_password_is_noted_does_not_deadlock(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let (token, _) = w.cloud.tokens.issue(ann, "phone").await.unwrap();
    sqlx::query(
        "INSERT INTO account_places (user_id, place, kind, seen_at)
         VALUES ($1, '\\x01', 'app-network', 0)",
    )
    .bind(ann)
    .execute(&w.db)
    .await
    .unwrap();
    let mut noting = w.db.begin().await.unwrap();
    sqlx::query("SELECT id FROM app_tokens WHERE id = $1 FOR KEY SHARE")
        .bind(token.id)
        .execute(&mut *noting)
        .await
        .unwrap();
    let pool = w.db.clone();
    let ending = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap();
        acloud_people::sessions::end_all(&mut tx, ann).await?;
        tx.commit().await?;
        Ok::<_, Error>(())
    });
    loop {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock')",
        )
        .fetch_one(&w.db)
        .await
        .unwrap();
        if waiting {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let noted = sqlx::query("UPDATE account_places SET seen_at = 1 WHERE user_id = $1")
        .bind(ann)
        .execute(&mut *noting)
        .await;

    assert!(noted.is_ok(), "{noted:?}");
    noting.commit().await.unwrap();
    ending.await.unwrap().unwrap();
}

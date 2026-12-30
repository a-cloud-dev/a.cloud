use std::time::Duration;

use acloud_base::Error;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
use sqlx::PgPool;

use crate::common::*;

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

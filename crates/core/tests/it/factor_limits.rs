use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::identity::Place;
use acloud_core::testing::aging::age_attempts;
use acloud_core::users::PasswordBy;
use sqlx::PgPool;

use crate::common::{World, user, world};
use crate::second_factor::enrolled;

#[sqlx::test]
async fn recovery_codes_end_with_the_last_passkey(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let factors = &w.cloud.identity.factors;
    let passkeys = &w.cloud.identity.passkeys;
    let first = passkeys.add(id, b"one", "Laptop", "{}").await.unwrap();
    let second = passkeys.add(id, b"two", "Phone", "{}").await.unwrap();
    factors.regenerate_recovery(id).await.unwrap();

    passkeys.remove(id, first).await.unwrap();
    assert_eq!(factors.recovery_remaining(id).await.unwrap(), 10);
    passkeys.remove(id, second).await.unwrap();
    assert_eq!(factors.recovery_remaining(id).await.unwrap(), 0);
}

#[sqlx::test]
async fn a_day_allows_a_hundred_wrong_codes_from_unknown_networks(db: PgPool) {
    let w = world(db.clone());
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;
    let factors = &w.cloud.identity.factors;
    let home = Place::network("192.0.2.1").unwrap();
    w.cloud.identity.guesses.know(id, &[home]).await.unwrap();

    let mut answered = 0;
    for number in 0..150_u32 {
        if number % 20 == 0 {
            sqlx::query(
                "UPDATE login_attempts SET started = started - 900 WHERE key NOT LIKE '2fa-day|%'",
            )
            .execute(&db)
            .await
            .unwrap();
        }
        let address = format!("198.51.100.{}", number % 200);
        match factors.guess(id, &address).await {
            Ok(_) => answered += 1,
            Err(Error::Throttled) => {}
            Err(error) => panic!("{error}"),
        }
    }

    assert_eq!(answered, 100);
    sqlx::query("UPDATE login_attempts SET started = started - 900 WHERE key NOT LIKE '2fa-day|%'")
        .execute(&db)
        .await
        .unwrap();
    assert!(factors.guess(id, "192.0.2.1").await.is_ok());
    let notices = w.cloud.identity.notices.list(id, 10).await.unwrap();
    let told: Vec<&str> = notices.iter().map(|notice| notice.kind.as_str()).collect();
    assert_eq!(told, ["codes_guessed"]);
}

async fn strangers_guess(w: &World, id: i64, many: u32) -> u32 {
    let mut answered = 0;
    for number in 0..many {
        let address = format!("198.51.100.{}", number % 200);
        match w.cloud.identity.factors.guess(id, &address).await {
            Ok(_) => answered += 1,
            Err(Error::Throttled) => {}
            Err(error) => unreachable!("{error}"),
        }
    }
    answered
}

#[sqlx::test]
async fn strangers_who_spend_their_codes_leave_the_owner_at_home(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;
    let home = Place::network("192.0.2.1").unwrap();
    w.cloud.identity.guesses.know(id, &[home]).await.unwrap();

    assert_eq!(strangers_guess(&w, id, 60).await, 30);

    let factors = &w.cloud.identity.factors;
    assert!(factors.guess(id, "192.0.2.1").await.is_ok());
}

#[sqlx::test]
async fn a_new_password_ends_the_pause_of_codes_and_warns_again(db: PgPool) {
    let w = world(db.clone());
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;
    for _ in 0..4 {
        strangers_guess(&w, id, 40).await;
        age_attempts(&db, 900, &["2fa|%", "2fa-strangers|%"])
            .await
            .unwrap();
    }
    assert_eq!(strangers_guess(&w, id, 1).await, 0);

    w.cloud
        .users
        .change_password(
            id,
            "a new and longer password".to_owned(),
            PasswordBy::Administrator(&By::System("test")),
        )
        .await
        .unwrap();

    assert_eq!(strangers_guess(&w, id, 60).await, 30);
    for _ in 0..4 {
        age_attempts(&db, 900, &["2fa|%", "2fa-strangers|%"])
            .await
            .unwrap();
        strangers_guess(&w, id, 40).await;
    }
    let notices = w.cloud.identity.notices.list(id, 10).await.unwrap();
    let warned = notices.iter().filter(|n| n.kind == "codes_guessed");
    assert_eq!(warned.count(), 2);
}

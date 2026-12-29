use acloud_base::Error;
use acloud_core::identity::Place;
use sqlx::PgPool;

use crate::common::{user, world};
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

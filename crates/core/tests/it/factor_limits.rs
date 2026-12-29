use sqlx::PgPool;

use crate::common::{user, world};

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

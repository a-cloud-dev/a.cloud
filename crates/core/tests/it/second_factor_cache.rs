use acloud_base::Error;
use acloud_core::identity::TwoFactorPolicy;
use sqlx::PgPool;

use crate::common::{user, world};
use crate::second_factor::enrolled;

#[sqlx::test]
async fn a_cached_password_stops_working_at_once_on_every_replica(db: PgPool) {
    let a = world(db.clone());
    let b = world(db.clone());
    let ann = user(&a, "ann").await;
    let bob = user(&a, "bob").await;
    let carol = user(&a, "carol").await;
    let password = "correct horse battery";
    for name in ["ann", "bob", "carol"] {
        b.cloud
            .tokens
            .authenticate(name, password, "c")
            .await
            .unwrap();
        b.cloud
            .tokens
            .authenticate(name, password, "c")
            .await
            .unwrap();
    }

    enrolled(&a, ann).await;
    assert!(matches!(
        b.cloud.tokens.authenticate("ann", password, "c").await,
        Err(Error::Unauthorized)
    ));

    a.cloud
        .identity
        .policy
        .set_two_factor(TwoFactorPolicy::All)
        .await
        .unwrap();
    assert!(matches!(
        b.cloud.tokens.authenticate("bob", password, "c").await,
        Err(Error::Unauthorized)
    ));

    a.cloud
        .identity
        .policy
        .set_two_factor(TwoFactorPolicy::Optional)
        .await
        .unwrap();
    b.cloud
        .tokens
        .authenticate("carol", password, "c")
        .await
        .unwrap();
    a.cloud
        .identity
        .passkeys
        .add(carol, b"credential-9", "Laptop", "{}")
        .await
        .unwrap();
    assert!(matches!(
        b.cloud.tokens.authenticate("carol", password, "c").await,
        Err(Error::Unauthorized)
    ));
    let _ = bob;
}

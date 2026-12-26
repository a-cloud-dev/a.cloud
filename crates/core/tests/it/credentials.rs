use acloud_base::Error;
use sqlx::PgPool;

use crate::common::{user, world};

#[sqlx::test]
async fn a_revoked_secret_stops_working_at_once_despite_the_cache(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let (_, secret) = w.cloud.tokens.issue(id, "phone").await.unwrap();
    w.cloud
        .tokens
        .authenticate("ann", &secret, "client")
        .await
        .unwrap();

    w.cloud.tokens.revoke_secret(id, &secret).await.unwrap();

    assert!(matches!(
        w.cloud.tokens.authenticate("ann", &secret, "client").await,
        Err(Error::Unauthorized)
    ));
    assert!(matches!(
        w.cloud.tokens.revoke_secret(id, &secret).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn credentials_never_print_the_hash_or_the_remember_token(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    w.cloud
        .users
        .set_remember_token(id, "remember-me-secret")
        .await
        .unwrap();

    let credentials = w.cloud.users.credentials(id).await.unwrap();
    let printed = format!("{credentials:?}");

    assert!(!printed.contains(&credentials.password));
    assert!(!printed.contains("remember-me-secret"));
    assert!(printed.contains("[redacted]"));
}

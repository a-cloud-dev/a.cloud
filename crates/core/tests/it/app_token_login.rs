use acloud_base::Error;
use sqlx::PgPool;

use crate::common::{user, world};

#[sqlx::test]
async fn the_account_password_never_logs_in_where_only_app_tokens_count(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let tokens = &w.cloud.tokens;

    assert!(matches!(
        tokens
            .authenticate_app_token("ann", "correct horse battery", "10.0.0.1")
            .await,
        Err(Error::Unauthorized)
    ));
    let (token, secret) = tokens.issue(id, "mail").await.unwrap();
    let (found, token_id) = tokens
        .authenticate_app_token("ANN", &secret, "10.0.0.1")
        .await
        .unwrap();
    assert_eq!((found.id, token_id), (id, token.id));
    assert!(tokens.is_app_token_active(id, token.id).await.unwrap());
}

#[sqlx::test]
async fn using_a_token_records_only_the_address_and_only_its_owner_lists_it(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let (token, secret) = w.cloud.tokens.issue(ann, "mail").await.unwrap();
    assert_eq!(w.cloud.tokens.list(ann).await.unwrap()[0].last_ip, None);

    w.cloud
        .tokens
        .authenticate_app_token("ann", &secret, "203.0.113.7")
        .await
        .unwrap();
    let listed = w.cloud.tokens.list(ann).await.unwrap();
    assert_eq!(listed[0].last_ip.as_deref(), Some("203.0.113.7"));
    assert!(w.cloud.tokens.list(bob).await.unwrap().is_empty());
    assert!(w.cloud.tokens.revoke(bob, token.id).await.is_err());
    assert_eq!(w.cloud.tokens.list(ann).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn a_revoked_token_or_a_disabled_user_is_no_longer_active(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let (first, _) = w.cloud.tokens.issue(id, "a").await.unwrap();
    let (second, _) = w.cloud.tokens.issue(id, "b").await.unwrap();

    w.cloud.tokens.revoke(id, first.id).await.unwrap();
    assert!(
        !w.cloud
            .tokens
            .is_app_token_active(id, first.id)
            .await
            .unwrap()
    );
    assert!(
        w.cloud
            .tokens
            .is_app_token_active(id, second.id)
            .await
            .unwrap()
    );

    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(
        !w.cloud
            .tokens
            .is_app_token_active(id, second.id)
            .await
            .unwrap()
    );
}

#[sqlx::test]
async fn repeated_wrong_tokens_are_throttled(db: PgPool) {
    let w = world(db);
    user(&w, "ann").await;
    let wrong = "x".repeat(72);
    let mut throttled = false;
    for _ in 0..60 {
        if matches!(
            w.cloud
                .tokens
                .authenticate_app_token("ann", &wrong, "10.0.0.2")
                .await,
            Err(Error::Throttled)
        ) {
            throttled = true;
            break;
        }
    }
    assert!(throttled);
}

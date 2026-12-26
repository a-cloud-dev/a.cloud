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
async fn wrong_agent_keys_do_not_throttle_passwords_of_the_same_address(db: PgPool) {
    let w = world(db);
    user(&w, "ann").await;
    let tokens = &w.cloud.tokens;
    let mut last = Ok(());
    for _ in 0..100 {
        last = tokens.count_agent_failure("10.0.0.1").await;
    }
    assert!(matches!(last, Err(Error::Throttled)));

    let signed_in = tokens
        .authenticate("ann", "correct horse battery", "10.0.0.1")
        .await;

    assert!(signed_in.is_ok());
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

async fn install(db: &PgPool, id: &str) {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
         VALUES ($1, '1.0.0', 'component',
                 jsonb_build_object('name', $1, 'names', jsonb_build_object('de', 'Post')), 0, 0)",
    )
    .bind(id)
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test]
async fn a_password_for_one_app_opens_only_that_app(db: PgPool) {
    let w = world(db.clone());
    let ann = user(&w, "ann").await;
    install(&db, "mail").await;
    install(&db, "chat").await;
    let tokens = &w.cloud.tokens;
    let (token, own) = tokens.issue_for(ann, "phone", Some("mail")).await.unwrap();
    let (_, whole) = tokens.issue(ann, "laptop").await.unwrap();

    let (found, id) = tokens
        .authenticate_for_app("mail", "ann", &own, "10.0.0.1")
        .await
        .unwrap();
    assert_eq!((found.id, id), (ann, token.id));
    for refused in [
        tokens
            .authenticate_for_app("chat", "ann", &own, "10.0.0.1")
            .await,
        tokens
            .authenticate_for_app("mail", "ann", &whole, "10.0.0.1")
            .await,
        tokens.authenticate_app_token("ann", &own, "10.0.0.1").await,
    ] {
        assert!(matches!(refused, Err(Error::Unauthorized)));
    }
    let mut opened = Vec::new();
    for (app, secret) in [("mail", &own), ("mail", &whole), ("chat", &own)] {
        let path = tokens.authenticate_for_path_of(app, "ann", secret, "10.0.0.1");
        opened.push(path.await.is_ok());
    }
    assert_eq!(opened, [true, true, false]);
    let dav = tokens.authenticate("ann", &own, "10.0.0.1").await;
    assert!(matches!(dav, Err(Error::Unauthorized)));

    sqlx::query("DELETE FROM plugins WHERE id = 'mail'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(tokens.list(ann).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn a_password_for_something_else_is_noticed_once_until_the_app_has_its_own(db: PgPool) {
    let w = world(db.clone());
    let ann = user(&w, "ann").await;
    install(&db, "mail").await;
    let tokens = &w.cloud.tokens;
    let notices = &w.cloud.identity.notices;
    let (_, whole) = tokens.issue(ann, "laptop").await.unwrap();
    let strange = "x".repeat(72);

    for (login, secret) in [("ann", &strange), ("bob", &whole)] {
        let refused = tokens
            .authenticate_for_app("mail", login, secret, "10.0.0.1")
            .await;
        assert!(refused.is_err());
    }
    assert!(notices.list(ann, 10).await.unwrap().is_empty());

    for _ in 0..2 {
        let refused = tokens
            .authenticate_for_app("mail", "ann", &whole, "10.0.0.1")
            .await;
        assert!(refused.is_err());
    }
    let found = notices.list(ann, 10).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, "app_password_needed");
    let details: serde_json::Value = serde_json::from_str(&found[0].message).unwrap();
    assert_eq!(
        details,
        serde_json::json!({"app": "mail", "en": "mail", "de": "Post"})
    );

    tokens.issue_for(ann, "phone", Some("mail")).await.unwrap();
    assert!(notices.list(ann, 10).await.unwrap().is_empty());
}

#[sqlx::test]
async fn single_sign_on_only_closes_the_password_to_clients_but_not_app_passwords(db: PgPool) {
    let w = world(db);
    let (ann, root) = (user(&w, "ann").await, user(&w, "root").await);
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .unwrap();
    let (_, app_password) = w.cloud.tokens.issue(ann, "phone").await.unwrap();
    let password = "correct horse battery";
    let signs_in = async |login: &str, secret: &str| {
        let answer = w.cloud.tokens.authenticate(login, secret, "10.0.0.1").await;
        answer.map(|_| ())
    };
    assert!(signs_in("ann", password).await.is_ok());

    w.cloud.identity.policy.set_sso_only(true).await.unwrap();

    for _ in 0..2 {
        assert!(matches!(
            signs_in("ann", password).await,
            Err(Error::Unauthorized)
        ));
    }
    assert!(signs_in("ann", &app_password).await.is_ok());
    assert!(signs_in("root", password).await.is_ok());
}

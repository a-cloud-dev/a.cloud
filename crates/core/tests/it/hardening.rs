use acloud_base::{Error, address_key};
use acloud_core::identity::{NewLoginSession, TwoFactorPolicy};
use futures_util::future::join_all;
use sqlx::PgPool;

use crate::common::{World, user, world};
use crate::second_factor::enrolled;

async fn remembered_and_signed_in(w: &World, id: i64) {
    sqlx::query("UPDATE users SET remember_token = 'remembered' WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    w.cloud
        .identity
        .sessions
        .create(NewLoginSession {
            user_id: id,
            method: "password".to_owned(),
            ip: "192.0.2.1".to_owned(),
            user_agent: "agent".to_owned(),
            sso: None,
        })
        .await
        .unwrap();
}

async fn logins_left(w: &World, id: i64) -> (bool, i64) {
    let remembered: bool =
        sqlx::query_scalar("SELECT remember_token IS NOT NULL FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&w.db)
            .await
            .unwrap();
    let sessions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM login_sessions WHERE user_id = $1")
            .bind(id)
            .fetch_one(&w.db)
            .await
            .unwrap();

    (remembered, sessions)
}

#[sqlx::test]
async fn adding_an_authenticator_ends_remembered_logins_and_other_sessions(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let other = user(&w, "bob").await;
    remembered_and_signed_in(&w, id).await;
    remembered_and_signed_in(&w, other).await;

    enrolled(&w, id).await;

    assert_eq!(logins_left(&w, id).await, (false, 0));
    assert_eq!(logins_left(&w, other).await, (true, 1));
}

#[sqlx::test]
async fn adding_a_passkey_ends_remembered_logins_and_other_sessions(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    remembered_and_signed_in(&w, id).await;

    w.cloud
        .identity
        .passkeys
        .add(id, b"credential", "Laptop", "{}")
        .await
        .unwrap();

    assert_eq!(logins_left(&w, id).await, (false, 0));
}

#[sqlx::test]
async fn a_policy_change_ends_remembered_logins_and_cannot_lock_out_its_author(db: PgPool) {
    let w = world(db);
    let admin = user(&w, "ann").await;
    remembered_and_signed_in(&w, admin).await;
    let policy = &w.cloud.identity.policy;

    let refused = policy.set_two_factor_by(TwoFactorPolicy::All, admin).await;
    assert!(matches!(refused, Err(Error::Invalid { .. })));
    assert_eq!(
        policy.two_factor().await.unwrap(),
        TwoFactorPolicy::Optional
    );
    assert!(logins_left(&w, admin).await.0);

    enrolled(&w, admin).await;
    remembered_and_signed_in(&w, admin).await;
    policy
        .set_two_factor_by(TwoFactorPolicy::All, admin)
        .await
        .unwrap();
    assert_eq!(policy.two_factor().await.unwrap(), TwoFactorPolicy::All);
    assert!(!logins_left(&w, admin).await.0);
}

#[sqlx::test]
async fn somebody_with_the_password_cannot_lock_out_the_real_person_from_elsewhere(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let factors = &w.cloud.identity.factors;

    for _ in 0..5 {
        factors.guess(id, "203.0.113.9").await.unwrap();
    }
    assert!(matches!(
        factors.guess(id, "203.0.113.9").await,
        Err(Error::Throttled)
    ));
    assert!(factors.guess(id, "198.51.100.7").await.is_ok());

    let mut allowed = 0;
    for last in 0..60 {
        if factors
            .guess(id, &format!("198.51.100.{last}"))
            .await
            .is_ok()
        {
            allowed += 1;
        }
    }
    assert!(allowed < 60, "there is a cap per person across addresses");
}

#[sqlx::test]
async fn current_password_checks_are_throttled_per_person(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let other = user(&w, "bob").await;
    let factors = &w.cloud.identity.factors;

    for _ in 0..10 {
        factors.guess_password(id).await.unwrap();
    }
    assert!(matches!(
        factors.guess_password(id).await,
        Err(Error::Throttled)
    ));
    assert!(factors.guess_password(other).await.is_ok());
    let guess = factors.guess_password(other).await.unwrap();
    factors.forgive(&guess).await.unwrap();
}

#[sqlx::test]
async fn password_spraying_from_one_address_across_names_is_throttled(db: PgPool) {
    let w = world(db);
    user(&w, "ann").await;
    let guesses = (0..60).map(|number| {
        let tokens = &w.cloud.tokens;
        async move {
            let login = format!("nobody{number}");
            tokens
                .authenticate(&login, "guess", "2001:db8:1:2::1")
                .await
        }
    });
    let refused = join_all(guesses)
        .await
        .iter()
        .filter(|answer| matches!(answer, Err(Error::Throttled)))
        .count();
    assert!(refused > 0);
    assert!(matches!(
        w.cloud
            .tokens
            .authenticate("nobody-else", "guess", "2001:db8:1:2:ffff::9")
            .await,
        Err(Error::Throttled)
    ));
    assert!(!matches!(
        w.cloud
            .tokens
            .authenticate("nobody-else", "guess", "2001:db8:1:3::1")
            .await,
        Err(Error::Throttled)
    ));
    assert_eq!(
        address_key("2001:db8:1:2::1"),
        address_key("2001:db8:1:2:ffff::9")
    );
}

#[sqlx::test]
async fn one_address_cannot_open_every_login_flow(db: PgPool) {
    let w = world(db);
    let mut opened = 0;
    for _ in 0..40 {
        if w.cloud
            .tokens
            .start_flow("Desktop", "192.0.2.50")
            .await
            .is_ok()
        {
            opened += 1;
        }
    }
    assert_eq!(opened, 20);
    assert!(
        w.cloud
            .tokens
            .start_flow("Desktop", "192.0.2.51")
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn an_administrator_reset_revokes_app_passwords_too(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;
    let (_, secret) = w.cloud.tokens.issue(id, "phone").await.unwrap();

    w.cloud
        .identity
        .factors
        .reset_all(&acloud_core::iam::By::System("test"), id)
        .await
        .unwrap();

    assert!(
        w.cloud
            .tokens
            .authenticate("ann", &secret, "c")
            .await
            .is_err()
    );
    assert!(w.cloud.tokens.list(id).await.unwrap().is_empty());
}

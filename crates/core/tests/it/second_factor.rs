use acloud_base::Error;
use acloud_core::identity::NewLoginSession;
use acloud_core::identity::TwoFactorPolicy;
use sqlx::PgPool;

use crate::common::{user, world};

pub async fn enrolled(w: &crate::common::World, id: i64) -> Vec<String> {
    w.cloud
        .identity
        .factors
        .begin_totp(id, "sealed-secret")
        .await
        .unwrap();
    w.cloud
        .identity
        .factors
        .confirm_totp(id, 100)
        .await
        .unwrap()
}

#[sqlx::test]
async fn enrolling_returns_ten_single_use_recovery_codes(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;

    let codes = enrolled(&w, id).await;

    assert_eq!(codes.len(), 10);
    assert!(codes.iter().all(|code| code.len() == 16));
    w.cloud
        .identity
        .factors
        .use_recovery(id, &codes[0])
        .await
        .unwrap();
    let again = w.cloud.identity.factors.use_recovery(id, &codes[0]).await;
    assert!(matches!(again, Err(Error::Unauthorized)));
    let lowercase = codes[1].to_lowercase();
    w.cloud
        .identity
        .factors
        .use_recovery(id, &lowercase)
        .await
        .unwrap();
    assert_eq!(
        w.cloud
            .identity
            .factors
            .recovery_remaining(id)
            .await
            .unwrap(),
        8
    );
    assert!(matches!(
        w.cloud
            .identity
            .factors
            .use_recovery(id, "NOTACODENOTACODE1")
            .await,
        Err(Error::Unauthorized)
    ));
    let fresh = w
        .cloud
        .identity
        .factors
        .regenerate_recovery(id)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.identity.factors.use_recovery(id, &codes[2]).await,
        Err(Error::Unauthorized)
    ));
    w.cloud
        .identity
        .factors
        .use_recovery(id, &fresh[0])
        .await
        .unwrap();
}

#[sqlx::test]
async fn a_time_step_is_accepted_once_and_never_again_or_earlier(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;

    assert!(w.cloud.identity.factors.claim_step(id, 101).await.unwrap());
    assert!(!w.cloud.identity.factors.claim_step(id, 101).await.unwrap());
    assert!(!w.cloud.identity.factors.claim_step(id, 100).await.unwrap());
    assert!(w.cloud.identity.factors.claim_step(id, 102).await.unwrap());
    let racers = futures_util::future::join_all(
        (0..8).map(|_| w.cloud.identity.factors.claim_step(id, 200)),
    )
    .await;
    assert_eq!(
        racers
            .into_iter()
            .filter(|won| *won.as_ref().unwrap())
            .count(),
        1
    );
}

#[sqlx::test]
async fn guessing_is_throttled_per_person_and_a_success_forgives(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let other = user(&w, "bob").await;

    for _ in 0..5 {
        w.cloud
            .identity
            .factors
            .guess(id, "198.51.100.1")
            .await
            .unwrap();
    }
    assert!(matches!(
        w.cloud.identity.factors.guess(id, "198.51.100.1").await,
        Err(Error::Throttled)
    ));
    assert!(
        w.cloud
            .identity
            .factors
            .guess(other, "198.51.100.1")
            .await
            .is_ok()
    );

    let guess = w
        .cloud
        .identity
        .factors
        .guess(other, "198.51.100.1")
        .await
        .unwrap();
    w.cloud.identity.factors.forgive(&guess).await.unwrap();
    for _ in 0..5 {
        w.cloud
            .identity
            .factors
            .guess(other, "198.51.100.1")
            .await
            .unwrap();
    }
}

#[sqlx::test]
async fn a_second_enrolment_cannot_overwrite_a_confirmed_authenticator(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;

    let again = w
        .cloud
        .identity
        .factors
        .begin_totp(id, "another-secret")
        .await;

    assert!(matches!(again, Err(Error::AlreadyExists(_))));
    let state = w.cloud.identity.factors.totp(id).await.unwrap().unwrap();
    assert_eq!(state.sealed_secret, "sealed-secret");
    assert!(state.is_confirmed);
}

#[sqlx::test]
async fn two_factor_turns_the_account_password_off_for_webdav_but_not_app_passwords(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let (_, secret) = w.cloud.tokens.issue(id, "phone").await.unwrap();
    let password = "correct horse battery";
    w.cloud
        .tokens
        .authenticate("ann", password, "c")
        .await
        .unwrap();
    w.cloud
        .tokens
        .authenticate("ann", &secret, "c")
        .await
        .unwrap();

    enrolled(&w, id).await;

    for _ in 0..40 {
        if w.cloud
            .tokens
            .authenticate("ann", password, "c")
            .await
            .is_err()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(matches!(
        w.cloud.tokens.authenticate("ann", password, "c").await,
        Err(Error::Unauthorized)
    ));
    w.cloud
        .tokens
        .authenticate("ann", &secret, "c")
        .await
        .unwrap();

    w.cloud
        .identity
        .factors
        .reset_all(&acloud_core::iam::By::System("test"), id)
        .await
        .unwrap();
    for _ in 0..200 {
        if w.cloud
            .tokens
            .authenticate("ann", password, "d")
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    w.cloud
        .tokens
        .authenticate("ann", password, "d")
        .await
        .unwrap();
}

#[sqlx::test]
async fn the_policy_decides_who_must_enrol_and_whose_password_stops_working(db: PgPool) {
    let w = world(db);
    let member = user(&w, "ann").await;
    let admin = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(admin)
        .execute(&w.db)
        .await
        .unwrap();
    let policy = &w.cloud.identity.policy;
    assert_eq!(
        policy.two_factor().await.unwrap(),
        TwoFactorPolicy::Optional
    );
    assert!(!policy.must_enroll(admin).await.unwrap());

    policy
        .set_two_factor(TwoFactorPolicy::Admins)
        .await
        .unwrap();
    assert!(policy.must_enroll(admin).await.unwrap());
    assert!(!policy.must_enroll(member).await.unwrap());
    assert!(
        w.cloud
            .tokens
            .authenticate("root", "correct horse battery", "c")
            .await
            .is_err()
    );
    assert!(
        w.cloud
            .tokens
            .authenticate("ann", "correct horse battery", "c")
            .await
            .is_ok()
    );

    policy.set_two_factor(TwoFactorPolicy::All).await.unwrap();
    assert!(policy.must_enroll(member).await.unwrap());
    enrolled(&w, member).await;
    assert!(!policy.must_enroll(member).await.unwrap());
    assert_eq!(TwoFactorPolicy::parse("nonsense"), None);
}

#[sqlx::test]
async fn passkeys_are_stored_listed_and_removed_per_person(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let other = user(&w, "bob").await;
    let handle = w.cloud.identity.passkeys.handle(id).await.unwrap();
    assert_eq!(handle, w.cloud.identity.passkeys.handle(id).await.unwrap());
    assert_eq!(
        w.cloud
            .identity
            .passkeys
            .user_for_handle(&handle)
            .await
            .unwrap(),
        id
    );

    let key = w
        .cloud
        .identity
        .passkeys
        .add(id, b"credential-1", "Laptop", "{}")
        .await
        .unwrap();
    assert!(
        w.cloud
            .identity
            .passkeys
            .add(other, b"credential-1", "Copy", "{}")
            .await
            .is_err()
    );
    assert_eq!(
        w.cloud.identity.passkeys.list(id).await.unwrap()[0].name,
        "Laptop"
    );
    assert!(w.cloud.identity.factors.has_factor(id).await.unwrap());
    assert!(w.cloud.identity.passkeys.remove(other, key).await.is_err());
    w.cloud.identity.passkeys.remove(id, key).await.unwrap();
    assert!(!w.cloud.identity.factors.has_factor(id).await.unwrap());
}

#[sqlx::test]
async fn an_administrator_reset_removes_every_factor_and_ends_the_sessions(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    enrolled(&w, id).await;
    w.cloud
        .identity
        .passkeys
        .add(id, b"credential-1", "Laptop", "{}")
        .await
        .unwrap();
    let token = w
        .cloud
        .identity
        .sessions
        .create(NewLoginSession {
            user_id: id,
            method: "password".to_owned(),
            ip: "203.0.113.1".to_owned(),
            user_agent: "x".to_owned(),
            sso: None,
        })
        .await
        .unwrap();
    assert_eq!(w.cloud.identity.factors.enrolled().await.unwrap().len(), 1);

    w.cloud
        .identity
        .factors
        .reset_all(&acloud_core::iam::By::System("test"), id)
        .await
        .unwrap();

    assert!(!w.cloud.identity.factors.has_factor(id).await.unwrap());
    assert!(
        w.cloud
            .identity
            .factors
            .enrolled()
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        w.cloud
            .identity
            .factors
            .recovery_remaining(id)
            .await
            .unwrap(),
        0
    );
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &token)
            .await
            .unwrap()
            .is_none()
    );
}

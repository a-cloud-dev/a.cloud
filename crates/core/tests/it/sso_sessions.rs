use acloud_core::identity::{NewLoginSession, SsoSession};
use acloud_core::users::UserUpdate;
use sqlx::PgPool;

use crate::common::{user, world};

fn new_session(user_id: i64, sso: Option<SsoSession>) -> NewLoginSession {
    NewLoginSession {
        user_id,
        method: "password".to_owned(),
        ip: "203.0.113.5".to_owned(),
        user_agent: "Firefox".to_owned(),
        sso,
    }
}

#[sqlx::test]
async fn sessions_are_listed_touched_and_ended_one_by_one_or_all_others(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let a = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, None))
        .await
        .unwrap();
    let b = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, None))
        .await
        .unwrap();
    let a_id = w
        .cloud
        .identity
        .sessions
        .touch(id, &a)
        .await
        .unwrap()
        .unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, "not-a-token")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id + 1, &a)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(w.cloud.identity.sessions.list(id).await.unwrap().len(), 2);

    w.cloud
        .identity
        .sessions
        .end_others(id, Some(a_id))
        .await
        .unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &b)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &a)
            .await
            .unwrap()
            .is_some()
    );
    w.cloud.identity.sessions.end(id, a_id).await.unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &a)
            .await
            .unwrap()
            .is_none()
    );
}

#[sqlx::test]
async fn disabling_losing_admin_rights_or_a_new_password_ends_every_session(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    let spare = user(&w, "spare").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(spare)
        .execute(&w.db)
        .await
        .unwrap();
    let update = |is_admin, is_disabled| UserUpdate {
        display_name: "Ann".to_owned(),
        email: None,
        is_admin,
        is_disabled,
        quota_bytes: None,
    };

    let t1 = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, None))
        .await
        .unwrap();
    w.cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            id,
            &update(false, false),
        )
        .await
        .unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &t1)
            .await
            .unwrap()
            .is_none()
    );

    let t2 = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, None))
        .await
        .unwrap();
    w.cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            id,
            &update(false, true),
        )
        .await
        .unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &t2)
            .await
            .unwrap()
            .is_none()
    );

    w.cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            id,
            &update(false, false),
        )
        .await
        .unwrap();
    let t3 = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, None))
        .await
        .unwrap();
    w.cloud
        .users
        .change_password(
            id,
            "another long password".to_owned(),
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        )
        .await
        .unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &t3)
            .await
            .unwrap()
            .is_none()
    );
}

#[sqlx::test]
async fn back_channel_logout_ends_by_subject_or_provider_session_and_clears_remember(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    let p = crate::sso::provider(&w, |_| {}).await;
    let sso = |sid: &str| SsoSession {
        provider_id: p.id,
        issuer: p.issuer.clone(),
        subject: "sub-1".to_owned(),
        provider_sid: Some(sid.to_owned()),
        id_token_sealed: Some("sealed-token".to_owned()),
    };
    let first = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, Some(sso("sid-1"))))
        .await
        .unwrap();
    let second = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, Some(sso("sid-2"))))
        .await
        .unwrap();
    let local = w
        .cloud
        .identity
        .sessions
        .create(new_session(id, None))
        .await
        .unwrap();
    w.cloud
        .users
        .set_remember_token(id, "remember")
        .await
        .unwrap();

    let ended = w
        .cloud
        .identity
        .sessions
        .end_for_subject(&p.issuer, None, Some("sid-1"))
        .await
        .unwrap();
    assert_eq!(ended, 1);
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &first)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &second)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        w.cloud
            .users
            .credentials(id)
            .await
            .unwrap()
            .remember_token
            .is_none()
    );

    w.cloud
        .identity
        .sessions
        .end_for_subject(&p.issuer, Some("sub-1"), None)
        .await
        .unwrap();
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &second)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        w.cloud
            .identity
            .sessions
            .touch(id, &local)
            .await
            .unwrap()
            .is_some()
    );
    let _ = p.id;
}

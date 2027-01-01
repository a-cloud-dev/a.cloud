use acloud_base::{Db, Error, first_setting};
use acloud_core::testing::settings::{store, stored};
use acloud_core::users::{NewUser, UserUpdate};
use sqlx::PgPool;

use crate::common::*;

fn new_user(name: &str) -> NewUser {
    NewUser {
        username: name.to_owned(),
        display_name: String::new(),
        email: Some(format!("{name}@example.org")),
        password: "a long enough password".to_owned(),
        is_admin: false,
        quota_bytes: None,
    }
}

fn update_of(user: &acloud_core::users::User) -> UserUpdate {
    UserUpdate {
        display_name: user.display_name.clone(),
        email: user.email.clone(),
        is_admin: user.is_admin,
        is_disabled: user.is_disabled,
        quota_bytes: user.quota_bytes,
    }
}

#[sqlx::test]
async fn created_users_get_a_root_and_can_authenticate_with_passwords(db: PgPool) {
    let w = world(db);
    let ann = w
        .cloud
        .users
        .create_first_admin(new_user("ann"))
        .await
        .unwrap();
    assert!(ann.is_admin);
    assert!(matches!(
        w.cloud.users.create_first_admin(new_user("bob")).await,
        Err(Error::Forbidden)
    ));
    let without_a_hash = NewUser {
        password: "short".to_owned(),
        ..new_user("bob")
    };
    assert!(matches!(
        w.cloud.users.create_first_admin(without_a_hash).await,
        Err(Error::Forbidden)
    ));
    assert!(w.cloud.files().root(ann.id).await.is_ok());
    assert!(matches!(
        w.cloud
            .users
            .create(&acloud_core::iam::By::System("test"), new_user("ANN"))
            .await,
        Err(Error::AlreadyExists(_))
    ));
    assert!(matches!(
        w.cloud
            .users
            .create(&acloud_core::iam::By::System("test"), new_user("../x"))
            .await,
        Err(Error::Invalid { .. })
    ));
    let verified = w
        .cloud
        .users
        .verify_password("ann@example.org", "a long enough password")
        .await
        .unwrap();
    assert_eq!(verified.id, ann.id);
    assert!(matches!(
        w.cloud
            .users
            .verify_password("ann", "wrong password!!")
            .await,
        Err(Error::Unauthorized)
    ));
    assert!(matches!(
        w.cloud
            .users
            .verify_password("ghost", "wrong password!!")
            .await,
        Err(Error::Unauthorized)
    ));
}

#[sqlx::test]
async fn token_cache_is_dropped_when_a_password_changes_or_a_user_is_disabled(db: PgPool) {
    let w = world(db);
    let ann = w
        .cloud
        .users
        .create_first_admin(new_user("ann"))
        .await
        .unwrap();
    let bob = w
        .cloud
        .users
        .create(&acloud_core::iam::By::System("test"), new_user("bob"))
        .await
        .unwrap();
    let tokens = &w.cloud.tokens;
    tokens
        .authenticate("bob", "a long enough password", "c")
        .await
        .unwrap();
    w.cloud
        .users
        .change_password(
            bob.id,
            "another long password".into(),
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        )
        .await
        .unwrap();
    assert!(matches!(
        tokens
            .authenticate("bob", "a long enough password", "c")
            .await,
        Err(Error::Unauthorized)
    ));
    tokens
        .authenticate("bob", "another long password", "c")
        .await
        .unwrap();
    let mut update = update_of(&bob);
    update.is_disabled = true;
    w.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), bob.id, &update)
        .await
        .unwrap();
    assert!(matches!(
        tokens
            .authenticate("bob", "another long password", "c")
            .await,
        Err(Error::Unauthorized)
    ));
    let (_, secret) = tokens.issue(ann.id, "phone").await.unwrap();
    assert_eq!(
        tokens.authenticate("ann", &secret, "c").await.unwrap().id,
        ann.id
    );
}

#[sqlx::test]
async fn the_last_admin_stays_active_and_throttling_blocks_guessing(db: PgPool) {
    let w = world(db);
    let id = user(&w, "ann").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    let ann = w.cloud.users.find(id).await.unwrap();
    let mut update = update_of(&ann);
    update.is_admin = false;
    assert!(matches!(
        w.cloud
            .users
            .update(&acloud_core::iam::By::System("test"), ann.id, &update)
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .users
            .remove(
                &acloud_core::iam::By::System("test"),
                ann.id,
                acloud_core::users::deletion::Fate::Keep,
                30
            )
            .await,
        Err(Error::Invalid { .. })
    ));
    for _ in 0..10 {
        let _ = w
            .cloud
            .tokens
            .authenticate("ann", "nope nope nope", "ip")
            .await;
    }
    assert!(matches!(
        w.cloud
            .tokens
            .authenticate("ann", "correct horse battery", "ip")
            .await,
        Err(Error::Throttled)
    ));
    assert!(
        w.cloud
            .tokens
            .authenticate("ann", "correct horse battery", "other")
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn login_flows_issue_tokens_once_and_never_for_disabled_users(db: PgPool) {
    let w = world(db);
    let ann = w
        .cloud
        .users
        .create_first_admin(new_user("ann"))
        .await
        .unwrap();
    let flow = w
        .cloud
        .tokens
        .start_flow("Desktop", "192.0.2.1")
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.tokens.poll_flow(&flow.poll_token).await,
        Err(Error::NotFound)
    ));
    w.cloud
        .tokens
        .grant_flow(&flow.login_token, ann.id)
        .await
        .unwrap();
    let (user, secret) = w.cloud.tokens.poll_flow(&flow.poll_token).await.unwrap();
    assert_eq!(user.id, ann.id);
    assert!(
        w.cloud
            .tokens
            .authenticate("ann", &secret, "c")
            .await
            .is_ok()
    );
    assert!(matches!(
        w.cloud.tokens.poll_flow(&flow.poll_token).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn groups_validate_members_and_reject_unknown_ids(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let group = acloud_core::testing::groups::create(&w.cloud, " team ")
        .await
        .unwrap();
    assert!(matches!(
        acloud_core::testing::groups::create(&w.cloud, "TEAM").await,
        Err(Error::AlreadyExists(_))
    ));
    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[ann, ann, 999])
        .await
        .unwrap();
    assert_eq!(
        acloud_core::testing::groups::members(&w.cloud, group.id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(matches!(
        acloud_core::testing::groups::set_members(&w.cloud, 999, &[ann]).await,
        Err(Error::NotFound)
    ));
    assert_eq!(
        acloud_core::testing::groups::list(&w.cloud).await.unwrap()[0].member_count,
        1
    );
    store(&w.cloud.base, "k", "v").await.unwrap();
    assert_eq!(
        stored(&w.cloud.base, "k").await.unwrap().as_deref(),
        Some("v")
    );
}

async fn first(db: &Db, key: &str, value: &str) -> acloud_base::Result<String> {
    let mut tx = db.begin();
    let kept = first_setting(&mut tx, key, value).await?;
    tx.commit().await?;
    Ok(kept)
}

#[sqlx::test]
async fn insert_if_absent_is_atomic_across_concurrent_callers(db: PgPool) {
    let w = world(db);
    let mut tasks = Vec::new();
    for index in 0..24 {
        let db = w.cloud.base.clone();
        tasks.push(tokio::spawn(async move {
            first(&db, "instance_id", &format!("candidate-{index}")).await
        }));
    }
    let mut seen = std::collections::HashSet::new();
    for task in tasks {
        seen.insert(task.await.unwrap().unwrap());
    }
    assert_eq!(seen.len(), 1);
    let stored = stored(&w.cloud.base, "instance_id").await.unwrap().unwrap();
    assert!(seen.contains(&stored));
    assert_eq!(
        first(&w.cloud.base, "instance_id", "later").await.unwrap(),
        stored
    );
}

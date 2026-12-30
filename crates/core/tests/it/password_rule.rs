use acloud_base::Error;
use acloud_base::passwords::RULE_UNREAD;
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::security_overview::set_password_min_length;
use acloud_core::testing::settings::store;
use acloud_core::users::{NewUser, PasswordBy};
use sqlx::PgPool;

use crate::common::{until, world};

fn newcomer(name: &str, password: &str) -> NewUser {
    NewUser {
        username: name.to_owned(),
        display_name: name.to_owned(),
        email: None,
        password: password.to_owned(),
        is_admin: false,
        quota_bytes: None,
    }
}

#[sqlx::test]
async fn a_stricter_password_rule_of_another_server_counts_at_once(db: PgPool) {
    let w = world(db);
    let by = &By::System("test");
    let twelve = "twelve-chars";
    let users = &w.cloud.users;
    users.create(by, newcomer("before", twelve)).await.unwrap();

    store(&w.cloud.base, "password_min_length", "14")
        .await
        .unwrap();

    let refused = users.create(by, newcomer("after", twelve)).await;
    let reason = refused.unwrap_err().to_string();
    assert!(reason.contains("at least 14"), "{reason}");
}

#[sqlx::test]
async fn a_server_shows_the_password_rule_that_another_one_was_given(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().unwrap();
    let other = Cloud::with_pool(db.clone(), data.path()).unwrap();
    let rights = other.rights();
    until(async || rights.leased_revision().is_some()).await;
    assert_eq!(other.instance.password_minimum().await.unwrap(), 10);

    set_password_min_length(&w.cloud.db, 14).await.unwrap();

    until(async || other.instance.password_minimum().await.unwrap() == 14).await;
}

#[sqlx::test]
async fn a_rule_that_cannot_be_read_is_said_and_costs_no_attempt(db: PgPool) {
    let w = world(db.clone());
    let users = &w.cloud.users;
    let old = "the-old-password";
    let anna = users
        .create(&By::System("test"), newcomer("anna", old))
        .await
        .unwrap();
    sqlx::query("ALTER TABLE settings RENAME TO settings_away")
        .execute(&db)
        .await
        .unwrap();

    let change = PasswordBy::Owner { keep_apps: true };
    let new = "the-new-password".to_owned();
    let refused = users.change_password(anna.id, new, change).await;

    let Err(Error::Invalid { field, reason }) = refused else {
        panic!("the rule was not asked");
    };
    assert_eq!((field, reason.as_str()), ("password", RULE_UNREAD));
    let counted: i64 = sqlx::query_scalar("SELECT count(*) FROM login_attempts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(counted, 0);
    sqlx::query("ALTER TABLE settings_away RENAME TO settings")
        .execute(&db)
        .await
        .unwrap();
    users.verify_password_of(anna.id, old).await.unwrap();
}

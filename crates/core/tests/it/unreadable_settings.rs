use acloud_base::audit;
use acloud_base::{Error, days};
use acloud_core::files::Permissions;
use acloud_core::identity::TwoFactorPolicy;
use acloud_core::shares::{NewGrantee, Share};
use acloud_core::testing::settings::store;
use sqlx::PgPool;

use crate::common::*;

fn hostile() -> Vec<String> {
    vec![
        String::new(),
        "tru".to_owned(),
        "adm".to_owned(),
        "-1".to_owned(),
        "99999999999999999999999999".to_owned(),
        i64::MAX.to_string(),
        "[".repeat(100_000),
        "&lol1;".repeat(10_000),
    ]
}

async fn stored(w: &World, key: &str, value: &str) {
    store(&w.cloud.base, key, value).await.expect("setting");
}

#[sqlx::test]
async fn an_unreadable_second_factor_policy_asks_everyone_for_one(db: PgPool) {
    let w = world(db);
    user(&w, "ann").await;
    let id = user(&w, "bob").await;
    let policy = &w.cloud.identity.policy;

    assert_eq!(
        policy.two_factor().await.unwrap(),
        TwoFactorPolicy::Optional
    );
    assert!(!policy.must_enroll(id).await.unwrap());

    for value in hostile() {
        stored(&w, "two_factor_policy", &value).await;
        assert_eq!(policy.two_factor().await.unwrap(), TwoFactorPolicy::All);
        assert!(policy.must_enroll(id).await.unwrap());
        let signed_in = w
            .cloud
            .tokens
            .authenticate("bob", "correct horse battery", "client")
            .await;
        assert!(matches!(signed_in, Err(Error::Unauthorized)));
    }
}

async fn hostile_links(db: PgPool, key: &str, check: impl Fn(Result<Share, Error>)) -> World {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    for value in hostile() {
        stored(&w, key, &value).await;
        let shares = &w.cloud.shares;
        let terms = terms(Permissions::VIEWER);
        let link = shares.create(ann, docs, NewGrantee::Link, terms).await;
        if let Ok(share) = &link {
            shares.delete(ann, share.id).await.unwrap();
        }
        check(link);
    }
    w
}

#[sqlx::test]
async fn an_unreadable_password_rule_asks_links_for_one(db: PgPool) {
    let w = hostile_links(db, "links.password_required", |link| {
        assert!(matches!(link, Err(Error::Invalid { .. })));
    })
    .await;

    assert!(
        w.cloud
            .instance
            .read()
            .await
            .unwrap()
            .link_password_required
    );
}

#[sqlx::test]
async fn an_unreadable_link_lifetime_still_ends_links(db: PgPool) {
    let w = hostile_links(db, "links.expiry_days", |link| {
        assert!(link.unwrap().expires_at.is_some());
    })
    .await;

    let read = w.cloud.instance.read().await.unwrap();
    assert_eq!(read.link_expiry_days, 1);
}

#[sqlx::test]
async fn an_unreadable_switch_for_links_keeps_them_off(db: PgPool) {
    let w = hostile_links(db, "links.enabled", |link| {
        assert!(matches!(link, Err(Error::Forbidden)));
    })
    .await;

    assert!(!w.cloud.instance.read().await.unwrap().links_enabled);
}

#[sqlx::test]
async fn unreadable_retention_days_delete_nothing(db: PgPool) {
    let w = world(db);
    sqlx::query(
        "INSERT INTO audit_events (at, actor_name, action, outcome, object_type, object_id, object_label, ip, user_agent)
         VALUES (extract(epoch FROM now())::bigint - 400 * 86400, 'x', 'a', 'ok', '', '', '', '', '')",
    )
    .execute(&w.db)
    .await
    .unwrap();

    for value in hostile() {
        stored(&w, "audit_retention_days", &value).await;
        let mut connection = w.cloud.base.connection().await.expect("connection");
        assert_eq!(audit::retention_days(&mut connection).await.unwrap(), 0);
        assert_eq!(audit::purge_expired(&w.cloud.base).await.unwrap(), 0);

        stored(&w, "retention.deleted_accounts_days", &value).await;
        let text = acloud_core::testing::settings::stored(
            &w.cloud.base,
            "retention.deleted_accounts_days",
        );
        let kept = text.await.unwrap();
        assert_eq!(days(kept.as_deref(), 30), 36_500, "{} bytes", value.len());
    }
}

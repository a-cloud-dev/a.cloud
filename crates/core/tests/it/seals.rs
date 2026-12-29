use std::collections::BTreeSet;

use acloud_core::seals::{Renewal, SEALED_COLUMNS, Seal};
use acloud_core::testing::settings::{store, stored};
use sqlx::PgPool;

use crate::common::{user, world};

const AI: &str = "ai.settings";
const MAIL: &str = "outgoing.server";

fn from_old_to_new(sealed: &str) -> Seal {
    match sealed.split_once(':') {
        Some(("new", _)) => Seal::Current,
        Some(("old", plain)) => Seal::Renewed(format!("new:{plain}")),
        _ => Seal::Unreadable,
    }
}

async fn totp(db: &PgPool, user: i64, sealed: &str) {
    sqlx::query("INSERT INTO user_security (user_id, totp_secret_sealed) VALUES ($1, $2)")
        .bind(user)
        .bind(sealed)
        .execute(db)
        .await
        .unwrap();
}

async fn all_totp(db: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT totp_secret_sealed FROM user_security ORDER BY user_id")
        .fetch_all(db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn every_sealed_column_of_the_database_is_renewed(db: PgPool) {
    let _world = world(db.clone());
    let found: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.table_name::text, c.column_name::text FROM information_schema.columns c
         JOIN information_schema.tables t USING (table_schema, table_name)
         WHERE c.table_schema = 'public' AND t.table_type = 'BASE TABLE'
           AND c.column_name LIKE '%sealed%'",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let known = SEALED_COLUMNS.map(|(table, column)| (table.to_owned(), column.to_owned()));
    assert_eq!(BTreeSet::from_iter(found), BTreeSet::from(known));
}

#[sqlx::test]
async fn old_seals_become_new_ones_and_unreadable_ones_stay(db: PgPool) {
    let w = world(db.clone());
    let (ada, ben, cleo) = (
        user(&w, "ada").await,
        user(&w, "ben").await,
        user(&w, "cleo").await,
    );
    totp(&db, ada, "old:ada").await;
    totp(&db, ben, "new:ben").await;
    totp(&db, cleo, "lost:cleo").await;
    store(
        &w.cloud.base,
        AI,
        r#"{"model":"m","sealed_api_key":"old:ai"}"#,
    )
    .await
    .unwrap();
    store(&w.cloud.base, MAIL, "not json").await.unwrap();

    let first = w.cloud.renew_seals(from_old_to_new).await.unwrap();
    let again = w.cloud.renew_seals(from_old_to_new).await.unwrap();

    let expected = |renewed| Renewal {
        renewed,
        unreadable: 1,
    };
    assert_eq!((first, again), (expected(2), expected(0)));
    assert_eq!(all_totp(&db).await, ["new:ada", "new:ben", "lost:cleo"]);
    let ai: serde_json::Value =
        serde_json::from_str(&stored(&w.cloud.base, AI).await.unwrap().unwrap()).unwrap();
    assert_eq!(
        ai,
        serde_json::json!({ "model": "m", "sealed_api_key": "new:ai" })
    );
    assert_eq!(
        stored(&w.cloud.base, MAIL).await.unwrap().as_deref(),
        Some("not json")
    );
    let told: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE action = 'instance.key.renew'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(told, 1);
}

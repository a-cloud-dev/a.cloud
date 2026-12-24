use acloud_core::Error;
use acloud_core::collections::MAX_OBJECT_BYTES;
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::collections::card;
use crate::common::{user, world};

#[sqlx::test]
async fn sync_tokens_report_changes_and_deletions(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let api = &world.cloud.collections;
    api.list(alice).await.unwrap();
    let start = api.changes_since(alice, "contacts", 0).await.unwrap();
    assert_eq!((start.token, start.changed.len()), (0, 0));
    for name in ["a", "b"] {
        let data = card(name, "Ada", "ada@example.org");
        api.put(
            alice,
            "contacts",
            &format!("{name}.vcf"),
            &data,
            Condition::None,
        )
        .await
        .unwrap();
    }
    let all = api.changes_since(alice, "contacts", 0).await.unwrap();
    assert_eq!((all.token, all.changed.len()), (2, 2));
    api.remove(alice, "contacts", "a.vcf", None).await.unwrap();
    let data = card("b", "Grace", "grace@example.org");
    api.put(alice, "contacts", "b.vcf", &data, Condition::None)
        .await
        .unwrap();
    let delta = api
        .changes_since(alice, "contacts", all.token)
        .await
        .unwrap();
    assert_eq!(delta.token, 4);
    let by_uri: Vec<(&str, bool)> = delta
        .changed
        .iter()
        .map(|c| (c.uri.as_str(), c.is_deleted))
        .collect();
    assert_eq!(by_uri, [("a.vcf", true), ("b.vcf", false)]);
    assert!(api.changes_since(alice, "contacts", 99).await.is_err());
}

#[sqlx::test]
async fn address_books_store_cards_and_search_them(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let api = &world.cloud.collections;
    for (uid, name, mail) in [
        ("1", "Ada Lovelace", "ada@example.org"),
        ("2", "Grace Hopper", "grace@navy.example"),
    ] {
        api.put(
            alice,
            "contacts",
            &format!("{uid}.vcf"),
            &card(uid, name, mail),
            Condition::None,
        )
        .await
        .unwrap();
    }
    let found = api.search(alice, "contacts", Some("GRACE")).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].uri, "2.vcf");
    assert_eq!(api.search(alice, "contacts", None).await.unwrap().len(), 2);
    let bad = api
        .put(
            alice,
            "contacts",
            "bad.vcf",
            "BEGIN:VCARD\r\nEND:VCARD\r\n",
            Condition::None,
        )
        .await;
    assert!(matches!(bad, Err(Error::Invalid { .. })));
    let huge = card("huge", &"a".repeat(MAX_OBJECT_BYTES), "h@example.org");
    let too_big = api
        .put(alice, "contacts", "huge.vcf", &huge, Condition::None)
        .await;
    assert!(matches!(too_big, Err(Error::Invalid { .. })));
}

#[sqlx::test]
async fn deleting_a_user_removes_the_contacts(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(alice)
        .execute(&world.db)
        .await
        .unwrap();
    let bob = user(&world, "bob").await;
    let api = &world.cloud.collections;
    api.put(
        bob,
        "contacts",
        "c.vcf",
        &card("c", "Bob", "b@example.org"),
        Condition::None,
    )
    .await
    .unwrap();
    world.cloud.users.delete(bob).await.unwrap();
    for table in ["dav_collections", "dav_objects", "dav_changes"] {
        let left: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(&world.db)
            .await
            .unwrap();
        assert_eq!(left, 0, "{table}");
    }
}

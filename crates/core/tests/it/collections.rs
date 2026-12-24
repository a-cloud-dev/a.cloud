use acloud_core::Error;
use acloud_core::collections::{CollectionPatch, NewCollection};
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::common::{user, world};

pub(crate) fn card(uid: &str, name: &str, email: &str) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{name}\r\nEMAIL:{email}\r\nEND:VCARD\r\n"
    )
}

#[sqlx::test]
async fn everybody_gets_one_default_address_book(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let api = &world.cloud.collections;
    let books = api.list(alice).await.unwrap();
    assert!(books.len() == 1 && books[0].is_default && books[0].uri == "contacts");
    let again = api.list(alice).await.unwrap();
    assert_eq!(again.len(), 1, "listing again adds nothing");
}

#[sqlx::test]
async fn collections_can_be_created_changed_and_deleted_but_the_default_stays(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let api = &world.cloud.collections;
    let work = NewCollection {
        uri: "work".into(),
        display_name: "Work".into(),
        color: "#112233".into(),
        ..NewCollection::default()
    };
    let created = api.create(alice, work.clone()).await.unwrap();
    assert!(!created.is_default && created.color == "#112233");
    assert!(matches!(
        api.create(alice, work).await,
        Err(Error::AlreadyExists(_))
    ));
    let patch = CollectionPatch {
        display_name: Some("Job".into()),
        ..CollectionPatch::default()
    };
    assert_eq!(
        api.update(alice, "work", patch).await.unwrap().display_name,
        "Job"
    );
    assert!(matches!(
        api.delete(alice, "contacts").await,
        Err(Error::Forbidden)
    ));
    api.delete(alice, "work").await.unwrap();
    assert!(matches!(
        api.find(alice, "work").await,
        Err(Error::NotFound)
    ));
    let bad = NewCollection {
        uri: "a/b".into(),
        ..NewCollection::default()
    };
    assert!(matches!(
        api.create(alice, bad).await,
        Err(Error::Invalid { .. })
    ));
}

#[sqlx::test]
async fn the_number_of_collections_is_limited(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let api = &world.cloud.collections;
    for index in 0..99 {
        let new = NewCollection {
            uri: format!("c{index}"),
            ..NewCollection::default()
        };
        api.create(alice, new).await.unwrap();
    }
    let one_more = NewCollection {
        uri: "overflow".into(),
        ..NewCollection::default()
    };
    assert!(matches!(
        api.create(alice, one_more).await,
        Err(Error::QuotaExceeded)
    ));
}

#[sqlx::test]
async fn objects_follow_etags_conditions_and_unique_uids(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let api = &world.cloud.collections;
    let data = card("u1", "Ada", "ada@example.org");
    let first = api
        .put(alice, "contacts", "u1.vcf", &data, Condition::MustNotExist)
        .await
        .unwrap();
    assert!(first.is_created && first.object.uid == "u1");
    let again = api
        .put(alice, "contacts", "u1.vcf", &data, Condition::MustNotExist)
        .await;
    assert!(matches!(again, Err(Error::Changed)));
    let stale = api
        .put(
            alice,
            "contacts",
            "u1.vcf",
            &data,
            Condition::EtagIs("stale".into()),
        )
        .await;
    assert!(matches!(stale, Err(Error::Changed)));
    let updated = card("u1", "Ada Lovelace", "ada@example.org");
    let second = api
        .put(
            alice,
            "contacts",
            "u1.vcf",
            &updated,
            Condition::EtagIs(first.object.etag.clone()),
        )
        .await
        .unwrap();
    assert!(!second.is_created && second.object.etag != first.object.etag);
    let clash = api
        .put(alice, "contacts", "other.vcf", &data, Condition::None)
        .await;
    assert!(
        matches!(clash, Err(Error::AlreadyExists(_))),
        "one UID per address book"
    );
    let calendar = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n";
    let no_card = api
        .put(alice, "contacts", "x.vcf", calendar, Condition::None)
        .await;
    assert!(matches!(no_card, Err(Error::Invalid { .. })));
    let removal = api.remove(alice, "contacts", "u1.vcf", Some("stale")).await;
    assert!(matches!(removal, Err(Error::Changed)));
    api.remove(alice, "contacts", "u1.vcf", Some(&second.object.etag))
        .await
        .unwrap();
    assert!(matches!(
        api.object(alice, "contacts", "u1.vcf").await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn other_people_cannot_see_or_touch_anything(db: PgPool) {
    let world = world(db);
    let alice = user(&world, "alice").await;
    let mallory = user(&world, "mallory").await;
    let api = &world.cloud.collections;
    let data = card("secret", "Ada", "ada@example.org");
    api.put(alice, "contacts", "s.vcf", &data, Condition::None)
        .await
        .unwrap();
    api.list(mallory).await.unwrap();
    assert!(matches!(
        api.object(mallory, "contacts", "s.vcf").await,
        Err(Error::NotFound)
    ));
    assert_eq!(
        api.heads(mallory, "contacts").await.unwrap().len(),
        0,
        "her own empty address book has the same name"
    );
    let overwrite = api
        .put(
            mallory,
            "contacts",
            "s.vcf",
            &data.replace("secret", "mine"),
            Condition::None,
        )
        .await
        .unwrap();
    assert!(overwrite.is_created, "her object, not alice's");
    assert_eq!(
        api.object(alice, "contacts", "s.vcf").await.unwrap().uid,
        "secret"
    );
    assert!(matches!(
        api.find(alice, "nope").await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        api.remove(mallory, "contacts", "ghost.vcf", None).await,
        Err(Error::NotFound)
    ));
}

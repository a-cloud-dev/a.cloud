use acloud_base::Ctx;
use acloud_core::testing::filing::Target;
use acloud_files::Permissions;
use acloud_files::properties::{self, Change, Property};
use sqlx::PgPool;

use crate::common::*;

async fn note(w: &World, person: i64, node: i64, value: &str) {
    let mut tx = w.cloud.base.begin();
    let ctx = Ctx::person(person, &w.cloud.iam);
    let change = Change::Set(Property {
        namespace: "urn:x".to_owned(),
        name: "note".to_owned(),
        value: value.to_owned(),
    });
    properties::change(&mut tx, &ctx, node, &[change])
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn notes(w: &World, person: i64, node: i64) -> Vec<String> {
    let mut c = w.cloud.base.connection().await.expect("connection");
    let ctx = Ctx::person(person, &w.cloud.iam);
    let mut found = properties::list(&mut c, &ctx, &[node]).await.unwrap();
    let own = found.remove(&node).unwrap_or_default();
    own.into_iter().map(|property| property.value).collect()
}

#[sqlx::test]
async fn a_copy_carries_only_the_properties_of_who_copies(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let shared = dir(&w, ann, root, "shared").await.node.id;
    share_with(&w, ann, shared, bob, Permissions::EDITOR).await;
    let original = file(&w, ann, shared, "a.txt", "x").await.node.id;
    note(&w, ann, original, "of ann").await;
    note(&w, bob, original, "of bob").await;

    let target = Target {
        parent_id: shared,
        name: "b.txt".to_owned(),
        is_overwrite: false,
    };
    let copy = w.cloud.files().copy(ann, original, target).await.unwrap();

    let copy = copy.entry.node.id;
    assert_eq!(notes(&w, ann, copy).await, ["of ann"]);
    assert!(notes(&w, bob, copy).await.is_empty());
    assert_eq!(notes(&w, bob, original).await, ["of bob"]);
}

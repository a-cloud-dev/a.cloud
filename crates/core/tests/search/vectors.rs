use std::sync::Arc;

use acloud_base::Error;
use acloud_core::testing::filing::Target;
use acloud_files::Permissions;
use acloud_search::{DIMENSIONS, EmbedKind, Embedder, EmbeddingChange, update_vectors};
use async_trait::async_trait;
use sqlx::PgPool;

use crate::kit::*;

const SYNONYMS: [(&str, &str); 4] = [
    ("dog", "hund"),
    ("food", "futter"),
    ("order", "bestellen"),
    ("cat", "katze"),
];

const DUPLICATE_FUNCTION: &str = "42723";
const DUPLICATE_OBJECT: &str = "42710";
const DUPLICATE_TABLE: &str = "42P07";

struct Concepts;

fn bucket(word: &str) -> usize {
    word.bytes().fold(7usize, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(usize::from(byte))
    }) % DIMENSIONS
}

fn vector(text: &str) -> Vec<f32> {
    let mut out = vec![0.0f32; DIMENSIONS];
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let word = word.to_lowercase();
        let concept = SYNONYMS
            .iter()
            .find(|(english, _)| *english == word)
            .map_or(word.as_str(), |(_, german)| *german)
            .to_owned();
        let stem: String = concept.chars().take(5).collect();
        out[bucket(&stem)] += 1.0;
    }
    let norm = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.0);
    out.iter().map(|v| v / norm).collect()
}

#[async_trait]
impl Embedder for Concepts {
    async fn embed(&self, _: &str, _: EmbedKind, texts: &[String]) -> Result<Vec<Vec<f32>>, Error> {
        Ok(texts.iter().map(|text| vector(text)).collect())
    }
}

async fn enabled(w: &World, admin: i64) {
    w.cloud.search.use_embedder(Arc::new(Concepts));
    let change = EmbeddingChange {
        enabled: true,
        model: "concepts-1".to_owned(),
        ..EmbeddingChange::default()
    };
    configure(w, admin, &change).await.unwrap();
}

#[sqlx::test]
async fn meaning_search_finds_what_words_do_not_and_respects_permissions(db: PgPool) {
    let w = world(db);
    if !has_vectors(&w).await {
        return;
    }
    let alice = admin(&w, "alice").await;
    let eve = user(&w, "eve").await;
    enabled(&w, alice).await;
    page(
        &w,
        alice,
        "Tierbedarf",
        "Hundefutter bestellen fuer das Lager",
    )
    .await;
    page(
        &w,
        alice,
        "Urlaub",
        "Der Urlaub wird im Kalender eingetragen",
    )
    .await;
    index(&w).await;
    let found = find(&w, alice, "dog food order").await;
    assert!(found.semantic);
    assert_eq!(
        titles(&found).first().map(String::as_str),
        Some("Tierbedarf")
    );
    let theirs = find(&w, eve, "dog food order").await;
    assert!(hits(&theirs).is_empty());
}

#[sqlx::test]
async fn embeddings_are_cached_by_content_and_model_and_switched_off_means_no_semantic(db: PgPool) {
    let w = world(db);
    if !has_vectors(&w).await {
        return;
    }
    let alice = admin(&w, "alice").await;
    enabled(&w, alice).await;
    page(&w, alice, "Hunde", "Hundefutter").await;
    index(&w).await;
    let cached: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM search_embedding_cache WHERE model = 'concepts-1'",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    assert!(cached > 0);
    sqlx::query("DELETE FROM search_chunk_vec")
        .execute(&w.db)
        .await
        .unwrap();
    index(&w).await;
    let after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM search_embedding_cache WHERE model = 'concepts-1'",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    assert_eq!(cached, after);
    let off = EmbeddingChange::default();
    configure(&w, alice, &off).await.unwrap();
    assert!(!find(&w, alice, "hunde").await.semantic);
}

async fn move_to(w: &World, user: i64, document: i64, parent_id: i64) {
    let target = Target {
        parent_id,
        name: "Katzenfutter.md".to_owned(),
        is_overwrite: false,
    };
    let moved = w.cloud.files().relocate(user, document, target).await;
    moved.expect("a move");
}

#[sqlx::test]
async fn a_stale_vector_row_of_a_moved_or_deleted_document_never_leaks(db: PgPool) {
    let w = world(db);
    if !has_vectors(&w).await {
        return;
    }
    let alice = admin(&w, "alice").await;
    let eve = user(&w, "eve").await;
    enabled(&w, alice).await;
    let root = root_id(&w, alice).await;
    let shared = dir(&w, alice, root, "Tiere").await.node.id;
    let text = "Katzenfutter bestellen";
    let document = file(&w, alice, shared, "Katzenfutter.md", text).await;
    let document = document.node.id;
    let share = share_with(&w, alice, shared, eve, Permissions::READ).await;
    index(&w).await;
    let seen = vec!["Katzenfutter".to_owned()];
    assert_eq!(titles(&find(&w, eve, "cat food").await), seen);

    move_to(&w, alice, document, root).await;
    assert!(hits(&find(&w, eve, "cat food").await).is_empty());
    assert_eq!(titles(&find(&w, alice, "cat food").await), seen);

    move_to(&w, alice, document, shared).await;
    index(&w).await;
    assert_eq!(titles(&find(&w, eve, "cat food").await), seen);
    w.cloud.shares().delete(alice, share.id).await.unwrap();
    assert!(hits(&find(&w, eve, "cat food").await).is_empty());

    w.cloud.files().trash(alice, document).await.unwrap();
    assert!(hits(&find(&w, alice, "cat food").await).is_empty());
}

struct Asking(PgPool);

#[async_trait]
impl Embedder for Asking {
    async fn embed(&self, _: &str, _: EmbedKind, texts: &[String]) -> Result<Vec<Vec<f32>>, Error> {
        sqlx::query("SELECT 1").execute(&self.0).await?;
        Ok(texts.iter().map(|text| vector(text)).collect())
    }
}

#[sqlx::test]
async fn no_connection_is_held_while_another_service_works_out_the_meaning(db: PgPool) {
    let w = world(db);
    if !has_vectors(&w).await {
        return;
    }
    let alice = admin(&w, "alice").await;
    enabled(&w, alice).await;
    page(&w, alice, "Tierbedarf", "Hundefutter bestellen").await;
    index(&w).await;
    let narrow = world(one_connection(&w.db).await);
    let asking = Asking(narrow.db.clone());
    narrow.cloud.search.use_embedder(Arc::new(asking));

    let found = find(&narrow, alice, "dog food order").await;

    assert!(found.semantic);
}

fn is_there_already(error: &Error) -> bool {
    let Error::Database(sqlx::Error::Database(refused)) = error else {
        return false;
    };
    matches!(
        refused.code().as_deref(),
        Some(DUPLICATE_FUNCTION | DUPLICATE_OBJECT | DUPLICATE_TABLE)
    )
}

#[sqlx::test]
async fn an_older_vector_extension_is_brought_to_the_version_of_the_image(db: PgPool) {
    let w = world(db);
    if !has_vectors(&w).await {
        return;
    }
    const VERSION: &str = "SELECT extversion FROM pg_extension WHERE extname = 'vector'";
    let mut c = w.db.acquire().await.unwrap();
    let shipped: String = sqlx::query_scalar(VERSION)
        .fetch_one(&mut *c)
        .await
        .unwrap();
    assert_ne!(shipped, "0.8.0");
    sqlx::query("UPDATE pg_extension SET extversion = '0.8.0' WHERE extname = 'vector'")
        .execute(&mut *c)
        .await
        .unwrap();

    if let Err(error) = update_vectors(&mut c).await {
        assert!(is_there_already(&error), "{error}");
        eprintln!("not shown: {shipped} creates what it has already, {error}");
        return;
    }

    let now: String = sqlx::query_scalar(VERSION)
        .fetch_one(&mut *c)
        .await
        .unwrap();
    assert_eq!(now, shipped);
}

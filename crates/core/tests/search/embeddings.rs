use acloud_base::Error;
use acloud_core::search::{EmbeddingChange, Kind};
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn embeddings_are_off_by_default_and_what_apps_store_is_excluded(db: PgPool) {
    let w = world(db);
    let settings = w.cloud.search.embedding_settings().await.unwrap();
    assert!(!settings.enabled && !settings.remote);
    assert!(!settings.kinds.contains(&Kind::Plugin));
    assert!(!settings.allows(Kind::File));
    assert!(w.cloud.search.embed_query("hallo").await.is_none());
}

#[sqlx::test]
async fn a_remote_endpoint_needs_an_explicit_confirmation_and_is_audited(db: PgPool) {
    let w = world(db);
    let admin = user(&w, "admin").await;
    let refused = w
        .cloud
        .search
        .configure_embeddings(
            admin,
            &EmbeddingChange {
                enabled: true,
                remote: true,
                endpoint: "https://api.example.org/v1".to_owned(),
                model: "text-embedding-3-small".to_owned(),
                rerank: false,
                confirm_remote: false,
                kinds: None,
            },
        )
        .await;
    assert!(matches!(
        refused,
        Err(Error::Invalid {
            field: "confirm",
            ..
        })
    ));
    assert!(!w.cloud.search.embedding_settings().await.unwrap().enabled);
    let settings = w
        .cloud
        .search
        .configure_embeddings(
            admin,
            &EmbeddingChange {
                enabled: true,
                remote: true,
                endpoint: "https://api.example.org/v1".to_owned(),
                model: "text-embedding-3-small".to_owned(),
                rerank: false,
                confirm_remote: true,
                kinds: None,
            },
        )
        .await
        .unwrap();
    assert!(settings.enabled && settings.remote);
    assert_eq!(settings.confirmed_by, Some(admin));
    assert!(settings.allows(Kind::File));
    assert!(!settings.allows(Kind::Plugin));
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE action = 'search.embeddings.configure'",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    assert_eq!(audited, 1);
}

#[sqlx::test]
async fn a_local_embedder_needs_no_confirmation(db: PgPool) {
    let w = world(db);
    let admin = user(&w, "admin").await;
    let settings = w
        .cloud
        .search
        .configure_embeddings(
            admin,
            &EmbeddingChange {
                enabled: true,
                ..EmbeddingChange::default()
            },
        )
        .await
        .unwrap();
    assert!(settings.enabled && !settings.remote);
}

use acloud_base::Error;
use acloud_search::{EmbeddingChange, EmbeddingSettings, Kind, embeddings};
use sqlx::PgPool;

use crate::kit::*;

async fn stored(w: &World) -> EmbeddingSettings {
    let mut connection = w.cloud.base.connection().await.unwrap();
    embeddings(&mut connection).await.unwrap()
}

async fn recorded(w: &World) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE action = 'search.embeddings.configure'",
    )
    .fetch_one(&w.db)
    .await
    .unwrap()
}

fn remote(confirm_remote: bool) -> EmbeddingChange {
    EmbeddingChange {
        enabled: true,
        remote: true,
        endpoint: "https://api.example.org/v1".to_owned(),
        model: "text-embedding-3-small".to_owned(),
        confirm_remote,
        ..EmbeddingChange::default()
    }
}

#[sqlx::test]
async fn embeddings_are_off_by_default_and_what_apps_store_is_excluded(db: PgPool) {
    let w = world(db);
    let settings = stored(&w).await;
    assert!(!settings.enabled && !settings.remote);
    assert!(!settings.kinds.contains(&Kind::Plugin));
    assert!(!settings.allows(Kind::File));
}

#[sqlx::test]
async fn a_remote_endpoint_needs_an_explicit_confirmation_and_is_audited(db: PgPool) {
    let w = world(db);
    let ada = admin(&w, "ada").await;
    let refused = configure(&w, ada, &remote(false)).await;
    let is_unconfirmed = |field| field == "confirm";
    assert!(matches!(refused, Err(Error::Invalid { field, .. }) if is_unconfirmed(field)));
    assert!(!stored(&w).await.enabled);

    let settings = configure(&w, ada, &remote(true)).await.unwrap();

    assert!(settings.enabled && settings.remote);
    assert_eq!(settings.confirmed_by, Some(ada));
    assert!(settings.allows(Kind::File));
    assert!(!settings.allows(Kind::Plugin));
    assert_eq!(recorded(&w).await, 1);
}

#[sqlx::test]
async fn texts_leave_the_server_only_over_https(db: PgPool) {
    let w = world(db);
    let ada = admin(&w, "ada").await;
    let plain = EmbeddingChange {
        endpoint: "http://api.example.org/v1".to_owned(),
        ..remote(true)
    };

    let refused = configure(&w, ada, &plain).await;

    let is_endpoint = |field| field == "endpoint";
    assert!(matches!(refused, Err(Error::Invalid { field, .. }) if is_endpoint(field)));
    assert!(!stored(&w).await.enabled);
}

#[sqlx::test]
async fn a_local_embedder_needs_no_confirmation(db: PgPool) {
    let w = world(db);
    let ada = admin(&w, "ada").await;
    let local = EmbeddingChange {
        enabled: true,
        ..EmbeddingChange::default()
    };
    let settings = configure(&w, ada, &local).await.unwrap();
    assert!(settings.enabled && !settings.remote);
}

#[sqlx::test]
async fn only_an_administrator_changes_what_leaves_the_server(db: PgPool) {
    let w = world(db);
    let bob = user(&w, "bob").await;

    let refused = configure(&w, bob, &remote(true)).await;

    assert!(matches!(refused, Err(Error::Forbidden)));
    assert!(!stored(&w).await.enabled);
    assert_eq!(recorded(&w).await, 0);
}

#[sqlx::test]
async fn a_change_and_its_entry_in_the_log_are_kept_or_undone_together(db: PgPool) {
    let w = world(db);
    let ada = admin(&w, "ada").await;
    let ctx = acloud_base::Ctx::person(ada, &w.cloud.iam);
    let mut tx = w.cloud.base.begin();
    let changed = acloud_search::configure(&mut tx, &ctx, ("", ""), &remote(true)).await;
    assert!(changed.unwrap().enabled);

    drop(tx);

    assert!(!stored(&w).await.enabled);
    assert_eq!(recorded(&w).await, 0);
}

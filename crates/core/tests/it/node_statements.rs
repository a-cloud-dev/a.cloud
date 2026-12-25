use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::common::*;
use acloud_base::Ctx;
use acloud_core::files::Permissions;
use acloud_core::testing::history as past;
use acloud_files::history::{self, activity, comments};
use acloud_files::versions::{self, Of};
use sqlx::PgPool;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

#[derive(Clone, Default)]
struct Statements(Arc<AtomicUsize>);

impl Statements {
    fn taken(&self) -> usize {
        self.0.swap(0, Ordering::Relaxed)
    }
}

impl Subscriber for Statements {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, _: &Event<'_>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

#[sqlx::test]
async fn the_past_of_a_file_stays_within_its_statements(pool: PgPool) {
    let w = world(pool.clone());
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let node = file(&w, ann, docs, "a.txt", "one").await.node.id;
    file(&w, ann, docs, "a.txt", "second").await;
    share_with(&w, ann, docs, bob, Permissions::VIEWER).await;
    let kept = past::versions(&w.cloud, bob, node).await.unwrap();
    let db = one_connection(&pool).await;
    let ctx = Ctx::person(bob, &w.cloud.iam);
    let mut tx = db.begin();
    let c = tx.conn().await.unwrap();
    comments(c, &ctx, node).await.unwrap();

    let statements = Statements::default();
    let _counting = tracing::subscriber::set_default(statements.clone());
    versions::list(c, &ctx, Of::Node(node)).await.unwrap();
    let of_node = statements.taken();
    versions::list(c, &ctx, Of::Ids(&[kept[0].id]))
        .await
        .unwrap();
    let by_ids = statements.taken();
    activity(c, &ctx, node).await.unwrap();
    let told = statements.taken();
    comments(c, &ctx, node).await.unwrap();
    let read = statements.taken();
    let said = history::comment(&mut tx, &ctx, node, "x").await.unwrap();
    let written = statements.taken();
    history::delete_comment(&mut tx, &ctx, node, said.id)
        .await
        .unwrap();
    let deleted = statements.taken();

    assert_eq!(
        [of_node, by_ids, told, read, written, deleted],
        [2, 1, 2, 2, 5, 2]
    );
}

use std::cell::Cell;
use std::sync::Once;

use crate::common::*;
use acloud_base::{Actor, Ctx, Gate, Lens, Result};
use acloud_core::files::Permissions;
use acloud_core::testing::history as past;
use acloud_files::history::{self, activity, comments};
use acloud_files::versions::{self, Of};
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

thread_local! {
    static STATEMENTS: Cell<usize> = const { Cell::new(0) };
}

static COUNTING: Once = Once::new();

struct Statements;

fn count() {
    COUNTING.call_once(|| {
        tracing::subscriber::set_global_default(Statements).unwrap();
        tracing::callsite::rebuild_interest_cache();
    });
    STATEMENTS.set(0);
}

fn taken() -> usize {
    STATEMENTS.replace(0)
}

struct Open;

#[async_trait]
impl Gate for Open {
    async fn allows(&self, _: &mut PgConnection, _: Actor, _: &str) -> Result<bool> {
        Ok(true)
    }

    async fn lenses(&self, _: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        Ok(vec![Lens::new(|held| held); actors.len()])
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
        STATEMENTS.set(STATEMENTS.get() + 1);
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
    let (db, _) = one_connection_and_gate(&pool).await;
    let ctx = Ctx::person(bob, &Open);
    let mut tx = db.begin();
    let c = tx.conn().await.unwrap();

    count();
    versions::list(c, &ctx, Of::Node(node)).await.unwrap();
    let of_node = taken();
    versions::list(c, &ctx, Of::Ids(&[kept[0].id]))
        .await
        .unwrap();
    let by_ids = taken();
    activity(c, &ctx, node).await.unwrap();
    let told = taken();
    comments(c, &ctx, node).await.unwrap();
    let read = taken();
    let said = history::comment(&mut tx, &ctx, node, "x").await.unwrap();
    let written = taken();
    history::delete_comment(&mut tx, &ctx, node, said.id)
        .await
        .unwrap();
    let deleted = taken();

    assert_eq!(
        [of_node, by_ids, told, read, written, deleted],
        [2, 1, 2, 2, 5, 2]
    );
}

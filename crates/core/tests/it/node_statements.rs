use crate::common::*;
use crate::statements::{count, taken};
use acloud_base::refusals::Refusal;
use acloud_base::{Actor, Ctx, Gate, Lens, Result, Verdict};
use acloud_core::testing::history as past;
use acloud_files::Permissions;
use acloud_files::history::{self, activity, comments};
use acloud_files::versions::{self, Of};
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};

pub(crate) struct Open;

#[async_trait]
impl Gate for Open {
    async fn allows(&self, _: &mut PgConnection, _: Actor, _: &str) -> Result<Verdict> {
        Ok(Verdict::Allowed)
    }

    fn refused(&self, _: Refusal) {}

    async fn lenses(&self, _: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>> {
        Ok(vec![Lens::new(|held| held); actors.len()])
    }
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
    share_with(&w, ann, docs, bob, Permissions::READ).await;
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

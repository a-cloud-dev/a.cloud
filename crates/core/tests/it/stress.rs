use std::time::{Duration, Instant};

use acloud_base::Error;
use acloud_core::testing::filing::{Condition, Put, Target};
use acloud_core::testing::history;
use acloud_files::Permissions;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use sqlx::PgPool;

use crate::common::*;

#[sqlx::test]
async fn random_concurrent_operations_keep_every_counter_and_size_consistent(db: PgPool) {
    let w = world(db);
    let users = vec![
        user(&w, "a").await,
        user(&w, "b").await,
        user(&w, "c").await,
    ];
    let mut roots = Vec::new();
    let mut shared = Vec::new();
    for owner in &users {
        let root = root_id(&w, *owner).await;
        roots.push(root);
        let folder = dir(&w, *owner, root, "share").await.node.id;
        shared.push(folder);
        for other in users.iter().filter(|other| *other != owner) {
            share_with(&w, *owner, folder, *other, Permissions::ALL).await;
        }
    }
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut handles = Vec::new();
    for seed in 0..8_u64 {
        let (cloud, files) = (w.cloud.clone(), w.cloud.files());
        let (users, roots, shared, db) =
            (users.clone(), roots.clone(), shared.clone(), w.db.clone());
        handles.push(tokio::spawn(async move {
            let mut rng = StdRng::seed_from_u64(seed);
            while Instant::now() < deadline {
                let me = users[rng.random_range(0..3)];
                let ids: Vec<i64> =
                    sqlx::query_scalar("SELECT id FROM nodes ORDER BY random() LIMIT 6")
                        .fetch_all(&db)
                        .await
                        .unwrap();
                let pick = |rng: &mut StdRng| ids[rng.random_range(0..ids.len())];
                let pool: Vec<i64> = roots
                    .iter()
                    .chain(shared.iter())
                    .chain(ids.iter())
                    .copied()
                    .collect();
                let parent = pool[rng.random_range(0..pool.len())];
                let name = format!("n{}", rng.random_range(0..6));
                let target = Target {
                    parent_id: parent,
                    name: name.clone(),
                    is_overwrite: rng.random_bool(0.3),
                };
                let outcome: Result<(), Error> = match rng.random_range(0..9) {
                    0 => files.create_dir(me, parent, &name).await.map(|_| ()),
                    1 | 2 => {
                        let text = "z".repeat(rng.random_range(0..50));
                        let blob = cloud
                            .blobs
                            .store(
                                futures_util::stream::iter([Ok::<_, std::io::Error>(
                                    bytes::Bytes::from(text),
                                )]),
                                None,
                                (),
                            )
                            .await
                            .unwrap()
                            .0;
                        files
                            .put(
                                me,
                                Put {
                                    parent_id: parent,
                                    name,
                                    blob,
                                    mtime: None,
                                    condition: Condition::None,
                                    checksum: None,
                                },
                            )
                            .await
                            .map(|_| ())
                    }
                    3 => files.trash(me, pick(&mut rng)).await,
                    4 => files.restore(me, pick(&mut rng)).await.map(|_| ()),
                    5 => files.relocate(me, pick(&mut rng), target).await.map(|_| ()),
                    6 => files.copy(me, pick(&mut rng), target).await.map(|_| ()),
                    7 => files.purge(me, pick(&mut rng)).await,
                    _ => match history::versions(&cloud, me, pick(&mut rng)).await {
                        Ok(found) if !found.is_empty() => {
                            files.restore_version(me, found[0].id).await.map(|_| ())
                        }
                        _ => Ok(()),
                    },
                };
                if let Err(Error::Database(error)) = outcome {
                    panic!("database failure: {error}");
                }
            }
        }));
    }
    for handle in handles {
        handle.await.unwrap();
    }
    let bad_sizes: i64 = sqlx::query_scalar(
        "WITH RECURSIVE live AS (SELECT id, id AS top FROM nodes WHERE trashed_at IS NULL \
         UNION ALL SELECT c.id, l.top FROM live l JOIN nodes c ON c.parent_id = l.id WHERE c.trashed_at IS NULL), \
         want AS (SELECT l.top, COALESCE(sum(n.size) FILTER (WHERE NOT n.is_dir), 0)::bigint AS total \
         FROM live l JOIN nodes n ON n.id = l.id GROUP BY l.top) \
         SELECT count(*) FROM nodes d JOIN want ON want.top = d.id \
         WHERE d.is_dir AND d.trashed_at IS NULL AND node_is_reachable(d.id) AND d.size <> want.total",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    let bad_owners: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM nodes c JOIN nodes p ON p.id = c.parent_id WHERE c.owner_id <> p.owner_id",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    let bad_counters: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users u JOIN file_counts f ON f.owner_id = u.id WHERE f.nodes <> (SELECT count(*) FROM nodes n WHERE n.owner_id = u.id) \
         OR f.version_bytes <> (SELECT COALESCE(sum(v.size), 0) FROM versions v WHERE v.owner_id = u.id) \
         OR EXISTS (SELECT 1 FROM versions v JOIN nodes n ON n.id = v.node_id WHERE v.owner_id <> n.owner_id)",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    assert_eq!((bad_sizes, bad_owners, bad_counters), (0, 0, 0));
}

use acloud_core::files::Permissions;
use acloud_core::search::backfill::Cursor;
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn renamed_moved_unshared_and_deleted_items_leave_the_old_results_within_one_cycle(
    db: PgPool,
) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, alice).await;
    let shared = dir(&w, alice, root, "Shared").await.node.id;
    let other = dir(&w, alice, root, "Other").await.node.id;
    let renamed = file(&w, alice, shared, "oldname.txt", "freshword content")
        .await
        .node
        .id;
    let moved = file(&w, alice, shared, "movedfile.txt", "freshword moving")
        .await
        .node
        .id;
    let gone = file(&w, alice, shared, "deletedfile.txt", "freshword deleted")
        .await
        .node
        .id;
    let share = share_with(&w, alice, shared, bob, Permissions::READ).await;
    index(&w).await;
    assert_eq!(hits(&find(&w, bob, "freshword").await).len(), 3);

    w.cloud
        .files
        .relocate(
            alice,
            renamed,
            acloud_core::files::Target {
                parent_id: shared,
                name: "newname.txt".to_owned(),
                is_overwrite: false,
            },
        )
        .await
        .unwrap();
    w.cloud
        .files
        .relocate(
            alice,
            moved,
            acloud_core::files::Target {
                parent_id: other,
                name: "movedfile.txt".to_owned(),
                is_overwrite: false,
            },
        )
        .await
        .unwrap();
    w.cloud.files.trash(alice, gone).await.unwrap();
    index(&w).await;
    let bobs = find(&w, bob, "freshword").await;
    assert_eq!(titles(&bobs), ["newname.txt"]);
    assert!(hits(&instant(&w, bob, "oldname").await).is_empty());
    assert_eq!(titles(&instant(&w, bob, "newname").await), ["newname.txt"]);
    let alices = find(&w, alice, "freshword").await;
    assert_eq!(hits(&alices).len(), 2);
    assert!(hits(&instant(&w, alice, "deletedfile").await).is_empty());

    w.cloud.shares.delete(alice, share.id).await.unwrap();
    index(&w).await;
    assert!(hits(&find(&w, bob, "freshword").await).is_empty());
    let docs: i64 =
        sqlx::query_scalar("SELECT count(*) FROM search_doc WHERE title = 'deletedfile.txt'")
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(docs, 0);
}

#[sqlx::test]
async fn file_event_and_contact_edits_and_deletes_follow_within_one_cycle(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let document = page(&w, alice, "Zebratitel", "altinhalt").await;
    put_event(&w, alice, "e1", "Quasarevent", "").await;
    put_card(&w, alice, "c1", "Pinguinkontakt").await;
    index(&w).await;
    for word in ["Zebratitel", "altinhalt", "Quasarevent", "Pinguinkontakt"] {
        assert_eq!(hits(&find(&w, alice, word).await).len(), 1, "{word}");
    }
    let root = root_id(&w, alice).await;
    w.cloud
        .files
        .relocate(
            alice,
            document,
            acloud_core::files::Target {
                parent_id: root,
                name: "Mangotitel.md".to_owned(),
                is_overwrite: false,
            },
        )
        .await
        .unwrap();
    file(&w, alice, root, "Mangotitel.md", "neuinhalt").await;
    put_event(&w, alice, "e1", "Tundraevent", "").await;
    sqlx::query("DELETE FROM dav_objects WHERE component = 'VCARD'")
        .execute(&w.db)
        .await
        .unwrap();
    index(&w).await;
    assert!(hits(&find(&w, alice, "Zebratitel").await).is_empty());
    assert_eq!(hits(&find(&w, alice, "neuinhalt").await).len(), 1);
    assert!(hits(&find(&w, alice, "Quasarevent").await).is_empty());
    assert_eq!(hits(&find(&w, alice, "Tundraevent").await).len(), 1);
    assert!(hits(&find(&w, alice, "Pinguinkontakt").await).is_empty());
}

#[sqlx::test]
async fn the_backfill_queues_existing_data_once_and_the_worker_indexes_it(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    file(&w, alice, root, "alpha.txt", "alphaword").await;
    page(&w, alice, "Giraffentitel", "text").await;
    put_event(&w, alice, "b1", "Kamelentermin", "").await;
    sqlx::query("DELETE FROM search_outbox")
        .execute(&w.db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM search_doc")
        .execute(&w.db)
        .await
        .unwrap();
    let first = w.cloud.search.backfill_all().await.unwrap();
    assert!(first >= 3);
    let again = w.cloud.search.backfill_all().await.unwrap();
    assert_eq!(first, again);
    let pending: i64 =
        sqlx::query_scalar("SELECT count(*) FROM search_outbox WHERE claimed_by IS NULL")
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert!(pending <= first);
    index(&w).await;
    for word in ["alphaword", "Giraffentitel", "Kamelentermin"] {
        assert_eq!(hits(&find(&w, alice, word).await).len(), 1, "{word}");
    }
}

#[sqlx::test]
async fn the_backfill_walks_its_sources_in_small_steps(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    for n in 0..5 {
        file(&w, alice, root, &format!("step{n}.txt"), "x").await;
    }
    sqlx::query("DELETE FROM search_outbox")
        .execute(&w.db)
        .await
        .unwrap();
    let mut cursor = Some(Cursor::default());
    let (mut steps, mut queued) = (0, 0);
    while let Some(at) = cursor {
        let step = w.cloud.search.backfill_step(at, 2).await.unwrap();
        queued += step.queued;
        steps += 1;
        cursor = step.next;
        assert!(steps < 50);
    }
    assert!(queued >= 5);
    assert!(steps > 3);
}

#[sqlx::test]
async fn the_backfill_runs_in_the_worker_reports_progress_and_can_start_only_once(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    file(&w, alice, root, "progress.txt", "progressword").await;
    index(&w).await;
    sqlx::query("DELETE FROM search_doc")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(!w.cloud.search.backfill_progress().await.unwrap().running);
    let started = w.cloud.search.backfill_start().await.unwrap();
    assert!(started.running && started.total >= 1);
    let again = w.cloud.search.backfill_start().await.unwrap();
    assert_eq!(again.started_at, started.started_at);
    index(&w).await;
    let done = w.cloud.search.backfill_progress().await.unwrap();
    assert!(!done.running && done.finished_at >= done.started_at && done.queued >= 1);
    assert_eq!(hits(&find(&w, alice, "progressword").await).len(), 1);
}

use crate::common::*;
use acloud_core::Error;
use acloud_core::files::{DesignCheckpoint, Permissions, Session};
use sqlx::PgPool;

const SESSION: Session = Session {
    is_checkpoint: true,
    window_seconds: 900,
};

fn state(seq: i64) -> DesignCheckpoint {
    DesignCheckpoint {
        seq,
        authority_state: format!("authority-{seq}").into_bytes(),
        latest_batch: format!("batch-{seq}").into_bytes(),
    }
}

async fn data(w: &World, bytes: &'static str) -> acloud_core::StoredBlob {
    w.cloud
        .files
        .blobs()
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from_static(
                bytes.as_bytes(),
            ))]),
            None,
        )
        .await
        .unwrap()
}

#[sqlx::test]
async fn design_checkpoint_is_compare_and_swap_with_the_drive_blob(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let carl = user(&w, "carl").await;
    let root = root_id(&w, ann).await;
    let original = file(&w, ann, root, "launch.figcraft", "placeholder")
        .await
        .node;
    let files = &w.cloud.files;
    share_with(&w, ann, original.id, bob, Permissions::VIEWER).await;

    assert!(matches!(
        files
            .save_design_node(
                bob,
                original.id,
                data(&w, "bad-viewer").await,
                &original.etag,
                SESSION,
                &state(1)
            )
            .await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        files
            .design_checkpoint(carl, original.id, &original.etag)
            .await,
        Err(Error::Forbidden | Error::NotFound)
    ));
    assert!(matches!(
        files
            .save_design_node(
                ann,
                original.id,
                data(&w, "bad-sequence").await,
                &original.etag,
                SESSION,
                &state(2)
            )
            .await,
        Err(Error::Changed)
    ));
    assert_eq!(files.find(ann, original.id).await.unwrap().node, original);

    let one = files
        .save_design_node(
            ann,
            original.id,
            data(&w, "v1").await,
            &original.etag,
            SESSION,
            &state(1),
        )
        .await
        .unwrap()
        .entry
        .node;
    assert_eq!(
        files
            .design_checkpoint(bob, original.id, &one.etag)
            .await
            .unwrap(),
        Some(state(1))
    );
    assert!(matches!(
        files
            .save_design_node(
                ann,
                original.id,
                data(&w, "stale").await,
                &original.etag,
                SESSION,
                &state(2)
            )
            .await,
        Err(Error::Changed)
    ));
    let granted = share_with(&w, ann, original.id, carl, Permissions::EDITOR).await;
    let two = files
        .save_design_node(
            carl,
            original.id,
            data(&w, "v2").await,
            &one.etag,
            SESSION,
            &state(2),
        )
        .await
        .unwrap()
        .entry
        .node;
    assert_eq!(
        files
            .design_checkpoint(ann, original.id, &two.etag)
            .await
            .unwrap(),
        Some(state(2))
    );
    w.cloud.shares.delete(ann, granted.id).await.unwrap();
    assert!(matches!(
        files
            .save_design_node(
                carl,
                original.id,
                data(&w, "revoked").await,
                &two.etag,
                SESSION,
                &state(3)
            )
            .await,
        Err(Error::Forbidden | Error::NotFound)
    ));
    assert!(matches!(
        files.design_checkpoint(carl, original.id, &two.etag).await,
        Err(Error::Forbidden | Error::NotFound)
    ));
    let external = files
        .save_node(
            ann,
            original.id,
            data(&w, "external").await,
            &two.etag,
            SESSION,
        )
        .await
        .unwrap()
        .entry
        .node;
    assert_eq!(
        files
            .design_checkpoint(ann, original.id, &external.etag)
            .await
            .unwrap(),
        None
    );
    assert!(matches!(
        files.design_checkpoint(ann, original.id, &two.etag).await,
        Err(Error::Changed)
    ));
}

#[sqlx::test]
async fn design_checkpoint_rejects_non_native_and_invalid_payloads(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let not_design = file(&w, ann, root, "demo.fig", "placeholder").await.node;
    let design = file(&w, ann, root, "demo.figcraft", "placeholder")
        .await
        .node;
    let files = &w.cloud.files;

    assert!(matches!(
        files
            .save_design_node(
                ann,
                not_design.id,
                data(&w, "wrong-type").await,
                &not_design.etag,
                SESSION,
                &state(1)
            )
            .await,
        Err(Error::NotFound)
    ));
    let invalid = DesignCheckpoint {
        authority_state: vec![0; 8 * 1024 * 1024 + 1],
        ..state(1)
    };
    assert!(matches!(
        files
            .save_design_node(
                ann,
                design.id,
                data(&w, "too-big").await,
                &design.etag,
                SESSION,
                &invalid
            )
            .await,
        Err(Error::Invalid { .. })
    ));
    assert_eq!(files.find(ann, design.id).await.unwrap().node, design);
}

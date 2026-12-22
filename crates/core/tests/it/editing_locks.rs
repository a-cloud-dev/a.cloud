use crate::common::*;
use crate::editing::{append, epoch, setup};
use acloud_core::Error;
use acloud_core::editing::{Editing, Limits, Lock, Submit};
use acloud_core::files::Permissions;
use sqlx::PgPool;
use std::time::Duration;

#[sqlx::test]
async fn a_lock_makes_everybody_else_wait_and_its_owner_edit(db: PgPool) {
    let s = setup(db).await;
    share_with(&s.w, s.ann, s.file, s.bob, Permissions::EDITOR).await;
    let epoch = epoch(&s).await;
    let editing = &s.w.cloud.editing;
    assert!(matches!(
        editing.acquire_lock(s.ann, s.file, "ann").await.unwrap(),
        Lock::Acquired { .. }
    ));
    assert!(
        matches!(editing.acquire_lock(s.bob, s.file, "bob").await.unwrap(), Lock::Held { by, .. } if by == "ann")
    );
    let refused = editing
        .submit(s.bob, s.file, "bob", epoch, vec![append("b1", 0, "x")])
        .await;
    assert!(matches!(refused, Err(Error::Locked)), "{refused:?}");
    let owned = editing
        .submit(s.ann, s.file, "ann", epoch, vec![append("a1", 0, "y")])
        .await
        .unwrap();
    assert!(matches!(owned, Submit::Accepted(_)));
    editing.release_lock(s.ann, s.file, "ann").await.unwrap();
    let after = editing
        .submit(s.bob, s.file, "bob", epoch, vec![append("b1", 0, "x")])
        .await
        .unwrap();
    assert!(matches!(after, Submit::Accepted(_)));
}

#[sqlx::test]
async fn a_lock_expires_and_is_released_when_its_connection_leaves(db: PgPool) {
    let s = setup(db).await;
    share_with(&s.w, s.ann, s.file, s.bob, Permissions::EDITOR).await;
    let epoch = epoch(&s).await;
    let short = Editing::new(
        s.w.db.clone(),
        s.w.cloud.files.clone(),
        s.w.cloud.iam.clone(),
    )
    .with_limits(Limits {
        lock_seconds: 2,
        ..Limits::default()
    });
    assert!(matches!(
        short.acquire_lock(s.ann, s.file, "ann").await.unwrap(),
        Lock::Acquired { .. }
    ));
    assert!(matches!(
        short
            .submit(s.bob, s.file, "bob", epoch, vec![append("b1", 0, "x")])
            .await,
        Err(Error::Locked)
    ));
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert!(matches!(
        short
            .submit(s.bob, s.file, "bob", epoch, vec![append("b1", 0, "x")])
            .await
            .unwrap(),
        Submit::Accepted(_)
    ));

    let editing = &s.w.cloud.editing;
    assert!(matches!(
        editing.acquire_lock(s.ann, s.file, "ann-2").await.unwrap(),
        Lock::Acquired { .. }
    ));
    editing.leave(s.file, "ann-2").await.unwrap();
    assert!(
        matches!(
            editing.acquire_lock(s.bob, s.file, "bob").await.unwrap(),
            Lock::Acquired { .. }
        ),
        "leaving released the lock"
    );
}

#[sqlx::test]
async fn viewers_and_strangers_cannot_lock(db: PgPool) {
    let s = setup(db).await;
    share_with(&s.w, s.ann, s.file, s.bob, Permissions::VIEWER).await;
    let editing = &s.w.cloud.editing;
    assert!(editing.acquire_lock(s.bob, s.file, "bob").await.is_err());
    assert!(matches!(
        editing.acquire_lock(s.cat, s.file, "cat").await,
        Err(Error::NotFound)
    ));
    assert!(editing.release_lock(s.cat, s.file, "cat").await.is_err());
}

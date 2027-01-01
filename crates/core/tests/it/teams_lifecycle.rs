use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::leaving::erase_team_folder;
use acloud_files::Permissions;
use sqlx::PgPool;

use crate::common::*;
use crate::teams::{group_of, names_at_root};

#[sqlx::test]
async fn the_team_has_its_own_trash_that_editors_share(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let cat = user(&w, "cat").await;
    let reader = user(&w, "reader").await;
    let editors = group_of(&w, "editors", &[ann, cat]).await;
    let readers = group_of(&w, "readers", &[reader]).await;
    let team = w.cloud.teams.create("Docs", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, editors, Permissions::EDITOR)
        .await
        .unwrap();
    w.cloud
        .teams
        .set_group(team.id, readers, Permissions::READ)
        .await
        .unwrap();
    let doc = file(&w, ann, team.node_id, "a.txt", "a").await;
    w.cloud.files().trash(ann, doc.node.id).await.unwrap();

    for member in [ann, cat] {
        let bin = w.cloud.files().trashed(member).await.unwrap();
        assert!(bin.iter().any(|entry| entry.node.id == doc.node.id));
    }
    assert!(w.cloud.files().trashed(reader).await.unwrap().is_empty());
    assert!(matches!(
        w.cloud.files().restore(reader, doc.node.id).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().purge(reader, doc.node.id).await,
        Err(Error::NotFound)
    ));
    let restored = w.cloud.files().restore(cat, doc.node.id).await.unwrap();
    assert_eq!(restored.node.parent_id, Some(team.node_id));
    assert!(w.cloud.files().trashed(ann).await.unwrap().is_empty());
    w.cloud.files().trash(cat, doc.node.id).await.unwrap();
    w.cloud.files().purge(ann, doc.node.id).await.unwrap();
    assert!(matches!(
        w.cloud.files().find(ann, doc.node.id).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn deleting_a_team_folder_keeps_the_files_until_it_is_purged(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let staff = group_of(&w, "staff", &[ann]).await;
    let team = w.cloud.teams.create("Old", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::EDITOR)
        .await
        .unwrap();
    let doc = file(&w, ann, team.node_id, "keep.txt", "precious").await;

    assert!(matches!(
        w.cloud.teams.purge(&By::System("test"), team.id).await,
        Err(Error::Forbidden)
    ));
    w.cloud.teams.delete(team.id).await.unwrap();
    assert!(matches!(
        w.cloud.files().find(ann, doc.node.id).await,
        Err(Error::NotFound)
    ));
    assert!(names_at_root(&w, ann).await.is_empty());
    assert!(
        w.cloud
            .teams
            .find(team.id)
            .await
            .unwrap()
            .deleted_at
            .is_some()
    );

    let successor = w.cloud.teams.create("Old", None).await.unwrap();
    assert!(matches!(
        w.cloud.teams.restore(team.id).await,
        Err(Error::AlreadyExists(_))
    ));
    w.cloud.teams.delete(successor.id).await.unwrap();
    w.cloud.teams.restore(team.id).await.unwrap();
    assert!(w.cloud.files().find(ann, doc.node.id).await.is_ok());

    w.cloud.teams.delete(team.id).await.unwrap();
    for folder in [team.id, successor.id] {
        erase_team_folder(&w.cloud.teams, &w.cloud.users, folder)
            .await
            .unwrap();
    }
    assert!(matches!(
        w.cloud.teams.find(team.id).await,
        Err(Error::NotFound)
    ));
}

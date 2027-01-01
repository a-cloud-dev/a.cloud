use acloud_base::Error;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, SharedWith};
use sqlx::PgPool;

use crate::common::*;

pub(crate) async fn group_of(w: &World, name: &str, members: &[i64]) -> i64 {
    let group = acloud_core::testing::groups::create(&w.cloud, name)
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&w.cloud, group.id, members)
        .await
        .unwrap();
    group.id
}

fn token_of(grantee: &SharedWith) -> String {
    match grantee {
        SharedWith::Link { token, .. } => token.clone(),
        _ => String::new(),
    }
}

pub(crate) async fn names_at_root(w: &World, user: i64) -> Vec<String> {
    let root = root_id(w, user).await;
    w.cloud
        .files()
        .children(user, root)
        .await
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect()
}

#[sqlx::test]
async fn members_of_a_group_see_the_folder_at_their_root_and_strangers_do_not(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let staff = group_of(&w, "staff", &[ann]).await;
    let team = w.cloud.teams.create("Marketing", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::EDITOR)
        .await
        .unwrap();

    let root = root_id(&w, ann).await;
    let listed = w.cloud.files().children(ann, root).await.unwrap();
    let mount = listed
        .iter()
        .find(|entry| entry.name == "Marketing")
        .unwrap();
    assert!(mount.is_mount);
    assert_eq!(mount.team_id, Some(team.id));
    assert_eq!(mount.node.id, team.node_id);
    assert_eq!(mount.permissions, Permissions::EDITOR);

    let note = file(&w, ann, team.node_id, "plan.txt", "launch").await;
    assert_ne!(note.node.owner_id, ann);
    assert_eq!(note.node.owner_id, team.account_id);

    assert!(names_at_root(&w, bob).await.is_empty());
    assert!(matches!(
        w.cloud.files().find(bob, note.node.id).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().children(bob, team.node_id).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn team_accounts_are_not_people(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let team = w.cloud.teams.create("Legal", None).await.unwrap();

    assert_eq!(w.cloud.users.count().await.unwrap(), 1);
    let listed = w.cloud.users.list("", 50, 0).await.unwrap();
    assert_eq!(listed.iter().map(|user| user.id).collect::<Vec<_>>(), [ann]);
    assert!(
        w.cloud
            .users
            .credentials_for_login("Legal")
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        w.cloud
            .users
            .begin_purge(&acloud_core::iam::By::System("test"), team.account_id, None)
            .await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud
            .users
            .change_password(
                team.account_id,
                "long enough password".to_owned(),
                acloud_core::users::PasswordBy::Owner { keep_apps: true }
            )
            .await,
        Err(Error::NotFound)
    ));
    assert_eq!(w.cloud.users.totals().await.unwrap().users, 1);
}

#[sqlx::test]
async fn roles_decide_what_a_member_may_do(db: PgPool) {
    let w = world(db);
    let reader = user(&w, "reader").await;
    let writer = user(&w, "writer").await;
    let lead = user(&w, "lead").await;
    let readers = group_of(&w, "readers", &[reader]).await;
    let writers = group_of(&w, "writers", &[writer]).await;
    let leads = group_of(&w, "leads", &[lead]).await;
    let team = w.cloud.teams.create("Sales", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, readers, Permissions::READ)
        .await
        .unwrap();
    w.cloud
        .teams
        .set_group(team.id, writers, Permissions::EDITOR)
        .await
        .unwrap();
    w.cloud
        .teams
        .set_group(team.id, leads, Permissions::ALL)
        .await
        .unwrap();
    let seed = file(&w, writer, team.node_id, "price.txt", "10").await;

    assert!(matches!(
        try_file(&w, reader, team.node_id, "x.txt", "x").await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        w.cloud.files().trash(reader, seed.node.id).await,
        Err(Error::Forbidden)
    ));
    let seen = w.cloud.files().find(reader, seed.node.id).await.unwrap();
    assert_eq!(seen.permissions, Permissions::READ);
    let by_writer = w
        .cloud
        .shares()
        .create(
            writer,
            team.node_id,
            Grantee::Link,
            terms(Permissions::READ),
        )
        .await;
    assert!(matches!(by_writer, Err(Error::Forbidden)));
    let by_lead = w
        .cloud
        .shares()
        .create(lead, team.node_id, Grantee::Link, terms(Permissions::READ))
        .await;
    assert!(by_lead.is_ok());
    w.cloud.files().trash(writer, seed.node.id).await.unwrap();
}

#[sqlx::test]
async fn a_removed_group_member_loses_access_and_their_links_stop_working(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let staff = group_of(&w, "staff", &[ann, bob]).await;
    let team = w.cloud.teams.create("Ops", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::ALL)
        .await
        .unwrap();
    let doc = file(&w, bob, team.node_id, "runbook.txt", "steps").await;
    let link = w
        .cloud
        .shares()
        .create(bob, doc.node.id, Grantee::Link, terms(Permissions::READ))
        .await
        .unwrap();
    let token = token_of(&link.with);
    assert!(w.cloud.shares().open_link(&token).await.is_ok());
    let bob_root = root_id(&w, bob).await;
    let before = etag(&w, bob, bob_root).await;

    acloud_core::testing::groups::set_members(&w.cloud, staff, &[ann])
        .await
        .unwrap();

    assert!(matches!(
        w.cloud.files().find(bob, doc.node.id).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        try_file(&w, bob, team.node_id, "late.txt", "x").await,
        Err(Error::NotFound)
    ));
    assert!(names_at_root(&w, bob).await.is_empty());
    assert_ne!(etag(&w, bob, bob_root).await, before);
    assert!(w.cloud.files().find(ann, doc.node.id).await.is_ok());
    assert!(w.cloud.shares().open_link(&token).await.is_err());
}

#[sqlx::test]
async fn quota_belongs_to_the_folder_and_not_to_the_uploader(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let staff = group_of(&w, "staff", &[ann]).await;
    let team = w.cloud.teams.create("Small", Some(10)).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::EDITOR)
        .await
        .unwrap();

    assert_eq!(
        w.cloud
            .files()
            .upload_limit(ann, team.node_id)
            .await
            .unwrap(),
        Some(10)
    );
    assert!(matches!(
        try_file(&w, ann, team.node_id, "big.bin", "12345678901").await,
        Err(Error::TeamFolderFull(name)) if name == "Small"
    ));
    file(&w, ann, team.node_id, "ok.bin", "123456").await;
    assert_eq!(w.cloud.teams.find(team.id).await.unwrap().usage.used, 6);
    assert_eq!(w.cloud.files().usage(ann).await.unwrap().used, 0);
    assert_eq!(
        w.cloud
            .files()
            .upload_limit(ann, team.node_id)
            .await
            .unwrap(),
        Some(4)
    );
    w.cloud.teams.set_quota(team.id, None).await.unwrap();
    assert_eq!(
        w.cloud
            .files()
            .upload_limit(ann, team.node_id)
            .await
            .unwrap(),
        None
    );
    assert!(matches!(
        w.cloud.teams.set_quota(team.id, Some(-1)).await,
        Err(Error::Invalid { .. })
    ));
}

#[sqlx::test]
async fn names_are_unique_and_renaming_moves_the_mount(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let staff = group_of(&w, "staff", &[ann]).await;
    let team = w.cloud.teams.create("Alpha", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::READ)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.teams.create("alpha", None).await,
        Err(Error::AlreadyExists(_))
    ));
    assert!(matches!(
        w.cloud.teams.create("a/b", None).await,
        Err(Error::Invalid { .. })
    ));
    let renamed = w.cloud.teams.rename(team.id, "Beta").await.unwrap();
    assert_eq!(renamed.name, "Beta");
    assert_eq!(names_at_root(&w, ann).await, ["Beta"]);
}

#[sqlx::test]
async fn a_home_folder_with_the_same_name_does_not_hide_the_team_folder(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let staff = group_of(&w, "staff", &[ann]).await;
    let root = root_id(&w, ann).await;
    dir(&w, ann, root, "Shared").await;
    let team = w.cloud.teams.create("Shared", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::READ)
        .await
        .unwrap();

    assert_eq!(names_at_root(&w, ann).await, ["Shared", "Shared (team)"]);
}

#[sqlx::test]
async fn unknown_groups_and_bad_permissions_are_refused(db: PgPool) {
    let w = world(db);
    let team = w.cloud.teams.create("Edge", None).await.unwrap();
    assert!(matches!(
        w.cloud
            .teams
            .set_group(team.id, 999, Permissions::READ)
            .await,
        Err(Error::NotFound)
    ));
    let group = group_of(&w, "g", &[]).await;
    for bad in [0, 2, 32] {
        assert!(matches!(
            w.cloud
                .teams
                .set_group(team.id, group, Permissions::from_bits(bad))
                .await,
            Err(Error::Invalid { .. })
        ));
    }
    w.cloud
        .teams
        .set_group(team.id, group, Permissions::from_bits(5))
        .await
        .unwrap();
    assert_eq!(
        w.cloud.teams.find(team.id).await.unwrap().groups[0]
            .permissions
            .bits(),
        5
    );
    w.cloud.teams.remove_group(team.id, group).await.unwrap();
    assert!(w.cloud.teams.find(team.id).await.unwrap().groups.is_empty());
}

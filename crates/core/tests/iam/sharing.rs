use acloud_base::{Error, Result};
use acloud_core::iam::Principal;
use acloud_files::Permissions;
use acloud_files::shares::Grantee;
use sqlx::PgPool;

use crate::common::*;
use crate::kit::{group, site_admin};

async fn give(w: &World, from: i64, node: i64, to: i64, permissions: Permissions) -> Result<i64> {
    let with = Grantee::Person(to);
    let shares = w.cloud.shares();
    let made = shares.create(from, node, with, terms(permissions));
    made.await.map(|share| share.id)
}

async fn forbid(w: &World, admin: i64, person: i64, action: &str) {
    let mut fields = crate::deny("Not this", &[action]);
    fields.principal = Some(Principal::User(person));
    crate::rule(&w.cloud, admin, &fields).await;
}

#[sqlx::test]
async fn who_may_not_read_hands_the_file_to_nobody(db: PgPool) {
    let w = world(db);
    let admin = site_admin(&w, "root").await;
    let (ann, bob) = (user(&w, "ann").await, user(&w, "bob").await);
    let (cat, dan) = (user(&w, "cat").await, user(&w, "dan").await);
    let home = root_id(&w, ann).await;
    let own = file(&w, ann, home, "own.txt", "own").await.node.id;
    let given = file(&w, ann, home, "given.txt", "given").await.node.id;
    share_with(&w, ann, given, bob, Permissions::ALL).await;
    let team = w.cloud.teams.create("Team", None).await.expect("team");
    let people = group(&w, "people", &[bob]).await;
    let joined = w
        .cloud
        .teams
        .set_group(team.id, people, Permissions::ALL)
        .await;
    let folder = joined.expect("member").node_id;
    let in_team = file(&w, bob, folder, "team.txt", "team").await.node.id;
    for (from, node) in [(ann, own), (bob, given), (bob, in_team)] {
        let allowed = give(&w, from, node, cat, Permissions::READ).await;
        allowed.expect("shared before the rule");
    }

    forbid(&w, admin, ann, "files.node.read").await;
    forbid(&w, admin, bob, "files.node.read").await;

    for (from, node) in [(ann, own), (bob, given), (bob, in_team)] {
        let refused = give(&w, from, node, dan, Permissions::READ).await;
        assert!(matches!(refused, Err(Error::Forbidden)), "{refused:?}");
        let earlier = w.cloud.files().find(cat, node).await.expect("still shared");
        assert!(earlier.node.content().is_ok());
    }
}

#[sqlx::test]
async fn nobody_hands_out_more_than_the_rules_leave_them(db: PgPool) {
    let w = world(db);
    let admin = site_admin(&w, "root").await;
    let (ann, bob) = (user(&w, "ann").await, user(&w, "bob").await);
    let home = root_id(&w, ann).await;
    let note = file(&w, ann, home, "note.txt", "x").await.node.id;
    forbid(&w, admin, ann, "files.node.update").await;

    let above = give(&w, ann, note, bob, Permissions::EDITOR).await;
    assert!(matches!(above, Err(Error::Forbidden)), "{above:?}");

    let within = give(&w, ann, note, bob, Permissions::READ).await;
    let share = within.expect("a share to read");
    let editor = terms(Permissions::EDITOR);
    let raised = w.cloud.shares().update(ann, share, editor).await;
    assert!(matches!(raised, Err(Error::Forbidden)), "{raised:?}");
}

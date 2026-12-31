use acloud_base::{Ask, Ctx};
use acloud_core::testing::plans::{
    Plans, fill_folder, looks_into, plan_here, rows_read, share_everything_below, trash_all_below,
};
use acloud_core::testing::plugin_fill::analyze;
use acloud_files::{By, Of, Permissions, View, list, whole};
use sqlx::PgPool;

use crate::common::*;
use crate::node_statements::Open;
use crate::teams::group_of;

const FEW_AND_MANY_SHARES: [usize; 2] = [2, 12];
const FEW: i32 = 3;
const MANY: i32 = 1200;
const WHERE_RIGHTS_ARE_WORKED_OUT: &str = "group_members";

#[derive(Clone, Copy, Debug)]
enum Way {
    ByName,
    Sorted,
    Whole,
}

const WAYS: [Way; 3] = [Way::ByName, Way::Sorted, Way::Whole];

async fn looks(pool: &PgPool, me: i64, of: Of<'_>, way: Way, plans: Plans) -> (usize, i64) {
    let (db, _) = one_connection_and_gate(pool).await;
    let ctx = Ctx::person(me, &Open);
    let mut tx = db.begin();
    let c = tx.conn().await.unwrap();
    plan_here(c, plans).await.unwrap();
    let ask = Ask::first(200);
    let sorted = View {
        sort: Some(By::Modified),
        ..View::default()
    };
    let before = looks_into(c, WHERE_RIGHTS_ARE_WORKED_OUT).await.unwrap();
    let found = match way {
        Way::ByName => {
            list(c, &ctx, of, &View::default(), &ask)
                .await
                .unwrap()
                .items
        }
        Way::Sorted => list(c, &ctx, of, &sorted, &ask).await.unwrap().items,
        Way::Whole => whole(c, &ctx, of).await.unwrap(),
    };
    let after = looks_into(c, WHERE_RIGHTS_ARE_WORKED_OUT).await.unwrap();
    (found.len(), after - before)
}

async fn worked_out_more_often(pool: &PgPool, me: i64, few: Of<'_>, many: Of<'_>) -> Vec<String> {
    let mut found = Vec::new();
    for way in WAYS {
        for plans in Plans::BOTH {
            let (short, of_few) = looks(pool, me, few, way, plans).await;
            let (long, of_many) = looks(pool, me, many, way, plans).await;
            assert!(short > 0 && long > short, "{way:?} {plans:?}");
            if of_many != of_few {
                found.push(format!(
                    "{way:?} {plans:?}: {of_few} for {short} rows, {of_many} for {long} rows"
                ));
            }
        }
    }
    found
}

#[sqlx::test]
async fn a_large_folder_works_out_rights_as_often_as_a_small_one(pool: PgPool) {
    let w = world(pool.clone());
    let mut found = Vec::new();
    for shares in FEW_AND_MANY_SHARES {
        found.push((shares, two_people_with_shares(&w, shares).await));
    }

    let is_once = |of: &[Vec<String>; 2]| of.iter().all(Vec::is_empty);
    assert!(found.iter().all(|(_, of)| is_once(of)), "{found:#?}");
}

async fn many_teams(w: &World, count: usize, members: &[i64]) {
    let staff = group_of(w, &format!("staff{count}"), members).await;
    for number in 0..count {
        let name = format!("Team {count} {number}");
        let team = w.cloud.teams.create(&name, None).await.unwrap().id;
        let set = w.cloud.teams.set_group(team, staff, Permissions::EDITOR);
        set.await.unwrap();
    }
}

async fn shared_folder(w: &World, owner: i64, guest: i64, entries: i32) -> i64 {
    let root = root_id(w, owner).await;
    let folder = dir(w, owner, root, &format!("with {entries}"))
        .await
        .node
        .id;
    fill_folder(&w.db, folder, entries).await.unwrap();
    share_with(w, owner, folder, guest, Permissions::READ).await;
    folder
}

async fn two_people_with_shares(w: &World, shares: usize) -> [Vec<String>; 2] {
    let ann = user(w, &format!("ann{shares}")).await;
    let bob = user(w, &format!("bob{shares}")).await;
    many_teams(w, shares, &[ann, bob]).await;
    let small = shared_folder(w, ann, bob, FEW).await;
    let large = shared_folder(w, ann, bob, MANY).await;

    analyze(&w.db).await.unwrap();

    let (few, many) = (Of::Folder(small), Of::Folder(large));
    let of_owner = worked_out_more_often(&w.db, ann, few, many).await;
    let of_guest = worked_out_more_often(&w.db, bob, few, many).await;
    [of_owner, of_guest]
}

#[sqlx::test]
async fn a_full_team_trash_works_out_rights_as_often_as_an_almost_empty_one(pool: PgPool) {
    let w = world(pool.clone());
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let mut found = Vec::new();
    for (person, count) in [(ann, FEW), (bob, MANY / 2)] {
        let staff = group_of(&w, &format!("staff {person}"), &[person]).await;
        let team = w.cloud.teams.create(&format!("Team {person}"), None).await;
        let team = team.unwrap();
        let set = w.cloud.teams.set_group(team.id, staff, Permissions::EDITOR);
        set.await.unwrap();
        fill_folder(&pool, team.node_id, count).await.unwrap();
        trash_all_below(&pool, team.node_id).await.unwrap();
    }

    analyze(&pool).await.unwrap();

    for plans in Plans::BOTH {
        let few = looks(&pool, ann, Of::Trashed, Way::Whole, plans).await;
        let many = looks(&pool, bob, Of::Trashed, Way::Whole, plans).await;
        found.push((few.1, many.1));
        assert!(few.0 > 0 && many.0 > few.0, "{plans:?}");
    }

    assert!(found.iter().all(|(few, many)| few == many), "{found:?}");
}

async fn shares_read(pool: &PgPool, me: i64, folder: i64, plans: Plans) -> i64 {
    let (db, _) = one_connection_and_gate(pool).await;
    let ctx = Ctx::person(me, &Open);
    let mut tx = db.begin();
    let c = tx.conn().await.unwrap();
    plan_here(c, plans).await.unwrap();
    let before = rows_read(c, "shares").await.unwrap();
    let found = whole(c, &ctx, Of::Folder(folder)).await.unwrap();
    assert_eq!(found.len(), usize::try_from(FEW).unwrap());
    rows_read(c, "shares").await.unwrap() - before
}

#[sqlx::test]
async fn a_listing_reads_no_more_shares_however_many_there_are_elsewhere(pool: PgPool) {
    let w = world(pool.clone());
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let small = dir(&w, ann, root, "small").await.node.id;
    let large = dir(&w, ann, root, "large").await.node.id;
    fill_folder(&pool, small, FEW).await.unwrap();
    fill_folder(&pool, large, 20_000).await.unwrap();
    share_everything_below(&pool, large).await.unwrap();
    analyze(&pool).await.unwrap();

    for plans in Plans::BOTH {
        let read = shares_read(&pool, ann, small, plans).await;
        assert!(read < 100, "{plans:?}: {read} rows of shares");
    }
}

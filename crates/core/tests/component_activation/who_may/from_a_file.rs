use acloud_apps::pools::{place, remove_pool, set_pool};
use acloud_apps::{Brought, begin_run, bring_in, end_run, give_up_runs, undo_run};
use acloud_core::iam::By;

use super::Tried;
use crate::samples::source;
use crate::support::World;

pub(super) async fn trying_brought(world: &World, by: &By<'_>) -> Tried {
    let sources = [source()];
    let mut tx = world.cloud.base.begin();
    let brought = bring_in(&mut tx, (&sources, &[]), by).await;
    drop(tx);
    let at = ("terraform-prod", "main", "server-one");
    let mut tx = world.cloud.base.begin();
    let begun = begin_run(&mut tx, at, &Brought::default(), by).await;
    let ended = end_run(&mut tx, 0, by).await;
    let undone = undo_run(&mut tx, 0, by).await;
    let given_up = give_up_runs(&world.cloud.base, &[], by).await;
    vec![
        ("bring_in", brought.map(drop)),
        ("begin_run", begun.map(drop)),
        ("end_run", ended),
        ("undo_run", undone.map(drop)),
        ("give_up_runs", given_up.map(drop)),
    ]
}

pub(super) async fn trying_pools(world: &World, by: &By<'_>) -> Tried {
    vec![
        ("set_pool", {
            let mut tx = world.cloud.base.begin();
            set_pool(&mut tx, "chat", 2, by).await
        }),
        ("place", {
            let mut tx = world.cloud.base.begin();
            place(&mut tx, "app", None, by).await
        }),
        ("remove_pool", {
            let mut tx = world.cloud.base.begin();
            remove_pool(&mut tx, "chat", by).await
        }),
    ]
}

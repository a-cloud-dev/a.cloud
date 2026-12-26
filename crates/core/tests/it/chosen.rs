use crate::common::*;
use acloud_base::{Ctx, Error};
use acloud_files::chosen::{Act, Chosen, Plan, plan};
use acloud_files::{Permissions, Relocation};
use sqlx::PgPool;

struct Scene {
    world: World,
    ann: i64,
    home: i64,
    shared: i64,
    inside: i64,
}

async fn given_to_read(db: PgPool) -> Scene {
    let world = world(db);
    let ann = user(&world, "ann").await;
    let bob = user(&world, "bob").await;
    let bob_root = root_id(&world, bob).await;
    let shared = dir(&world, bob, bob_root, "Plans").await.node.id;
    let inside = file(&world, bob, shared, "plan.txt", "x").await.node.id;
    share_with(&world, bob, shared, ann, Permissions::READ).await;
    let home = root_id(&world, ann).await;
    Scene {
        world,
        ann,
        home,
        shared,
        inside,
    }
}

impl Scene {
    async fn plan(&self, act: Act, ids: &[i64]) -> Plan {
        let cloud = &self.world.cloud;
        let mut c = cloud.base.connection().await.unwrap();
        let chosen = Chosen {
            act,
            ids,
            names: &[],
        };
        let ctx = Ctx::person(self.ann, &cloud.iam);
        plan(&mut c, &ctx, &chosen).await.unwrap()
    }

    async fn refusal(&self, act: Act, id: i64) -> Option<&'static str> {
        let plan = self.plan(act, &[id]).await;
        plan.refused.first().map(|(_, error)| match error {
            Error::Forbidden => "forbidden",
            Error::NotFound => "not found",
            _ => "other",
        })
    }
}

#[sqlx::test]
async fn a_file_given_to_read_is_copied_and_starred_but_not_moved_or_trashed(db: PgPool) {
    let scene = given_to_read(db).await;
    let to = |folder, how| Act::Relocate { folder, how };
    let (home, shared, inside) = (scene.home, scene.shared, scene.inside);

    for (act, id, expected) in [
        (Act::Star(true), inside, None),
        (to(home, Relocation::Copy), inside, None),
        (to(shared, Relocation::Copy), inside, Some("forbidden")),
        (to(home, Relocation::Move), inside, Some("forbidden")),
        (to(home, Relocation::Move), shared, Some("forbidden")),
        (Act::Trash, inside, Some("forbidden")),
        (Act::Trash, shared, None),
        (Act::Purge, inside, Some("not found")),
        (Act::Trash, i64::MAX, Some("not found")),
    ] {
        assert_eq!(scene.refusal(act, id).await, expected, "{act:?} {id}");
    }
}

#[sqlx::test]
async fn what_lies_inside_another_chosen_folder_is_no_step_of_its_own(db: PgPool) {
    let scene = given_to_read(db).await;
    let chosen = [scene.inside, scene.shared];
    let copy = Act::Relocate {
        folder: scene.home,
        how: Relocation::Copy,
    };

    let copied = scene.plan(copy, &chosen).await;
    let starred = scene.plan(Act::Star(true), &chosen).await;

    let ids = |plan: Plan| plan.steps.iter().map(|step| step.id).collect::<Vec<_>>();
    assert_eq!(ids(copied), [scene.shared]);
    assert_eq!(ids(starred), chosen);
}

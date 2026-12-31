use acloud_apps::ComponentError;
use acloud_apps::management::{Ending, Owned, adopt, allow_again, end};
use acloud_apps::pools::{Pool, place, pools, remove_pool, set_pool};
use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_people::managers::{Ability, ManagerKey, NewKey};
use sqlx::PgPool;

use crate::backup::restored;
use crate::managed::{OF_APPS, by_key, key, started, taken, wanted};
use crate::support::{TestResult, World};
use crate::undone::SOMEBODY_WAITS;

type Outcome = Result<(), ComponentError>;

async fn set(world: &World, pool: &str, servers: u32, by: &By<'_>) -> Outcome {
    committed(&world.cloud, async |tx| {
        set_pool(tx, pool, servers, by).await
    })
    .await
}

async fn removed(world: &World, pool: &str, by: &By<'_>) -> Outcome {
    committed(&world.cloud, async |tx| remove_pool(tx, pool, by).await).await
}

async fn placed(world: &World, app: &str, pool: Option<&str>, by: &By<'_>) -> Outcome {
    committed(&world.cloud, async |tx| place(tx, app, pool, by).await).await
}

async fn adopted(world: &World, pool: &str, by: &By<'_>) -> Outcome {
    committed(&world.cloud, async |tx| {
        adopt(tx, Owned::Pool(pool), by).await
    })
    .await
}

async fn ended(world: &World, what: Ending<'_>, by: &By<'_>) -> Outcome {
    committed(&world.cloud, async |tx| end(tx, what, by).await).await
}

async fn all(world: &World) -> TestResult<Vec<Pool>> {
    Ok(pools(&mut *world.cloud.connection().await?).await?)
}

fn pool(name: &str, servers: i32, manager: Option<&str>, apps: &[&str]) -> Pool {
    Pool {
        name: name.to_owned(),
        servers,
        manager_id: manager.map(str::to_owned),
        set_name: manager.map(|_| "office".to_owned()),
        apps: apps.iter().map(|app| (*app).to_owned()).collect(),
    }
}

async fn weaker(world: &World, root: i64, abilities: &[Ability]) -> TestResult<ManagerKey> {
    let manager = NewKey {
        name: "weaker".to_owned(),
        ..wanted("terraform-prod", abilities, &[])
    };
    key(world, root, &manager).await
}

fn is_forbidden(outcome: &Outcome) -> bool {
    matches!(outcome, Err(ComponentError::Core(Error::Forbidden)))
}

#[sqlx::test]
async fn an_administrator_makes_a_pool_and_puts_apps_into_it(db: PgPool) -> TestResult {
    let (world, _, root, _) = started(db).await?;
    let anna = world.cloud.by(root);

    set(&world, "chat", 2, &anna).await?;
    set(&world, "mail", 1, &anna).await?;
    placed(&world, "base", Some("chat"), &anna).await?;
    placed(&world, "app", Some("chat"), &anna).await?;
    set(&world, "chat", 3, &anna).await?;
    placed(&world, "app", Some("mail"), &anna).await?;

    assert_eq!(
        all(&world).await?,
        [
            pool("chat", 3, None, &["base"]),
            pool("mail", 1, None, &["app"])
        ]
    );
    placed(&world, "app", None, &anna).await?;
    assert_eq!(all(&world).await?[1], pool("mail", 1, None, &[]));
    for refused in [
        set(&world, "Chat", 1, &anna).await,
        set(&world, "", 1, &anna).await,
        set(&world, "chat", 0, &anna).await,
        set(&world, "chat", 101, &anna).await,
    ] {
        assert!(
            matches!(refused, Err(ComponentError::Core(Error::Invalid { .. }))),
            "{refused:?}"
        );
    }
    for unknown in [
        placed(&world, "app", Some("nobody"), &anna).await,
        placed(&world, "gone", Some("chat"), &anna).await,
        removed(&world, "nobody", &anna).await,
    ] {
        assert!(
            matches!(unknown, Err(ComponentError::Core(Error::NotFound))),
            "{unknown:?}"
        );
    }
    Ok(())
}

#[sqlx::test]
async fn a_removed_pool_frees_its_apps_and_a_removed_app_leaves_its_place(
    db: PgPool,
) -> TestResult {
    let (world, _, root, _) = started(db).await?;
    let anna = world.cloud.by(root);
    set(&world, "chat", 1, &anna).await?;
    set(&world, "mail", 1, &anna).await?;
    placed(&world, "app", Some("chat"), &anna).await?;
    placed(&world, "middle", Some("mail"), &anna).await?;

    removed(&world, "chat", &anna).await?;
    assert_eq!(all(&world).await?, [pool("mail", 1, None, &["middle"])]);
    for gone in ["app", "middle"] {
        world.turn(gone, false).await?;
        world.uninstall(gone).await?;
    }

    assert_eq!(all(&world).await?, [pool("mail", 1, None, &[])]);
    Ok(())
}

#[sqlx::test]
async fn a_key_needs_the_ability_for_pools_and_for_an_app_both(db: PgPool) -> TestResult {
    let (world, _, root, full) = started(db).await?;
    let full = by_key(&world, &full);
    taken(&world, &full, &["app"]).await?;
    set(&world, "chat", 1, &full).await?;
    placed(&world, "app", Some("chat"), &full).await?;
    let of_apps = weaker(&world, root, &OF_APPS).await?;
    let of_pools = weaker(&world, root, &[Ability::WritePools]).await?;
    let (of_apps, of_pools) = (by_key(&world, &of_apps), by_key(&world, &of_pools));

    for refused in [
        set(&world, "chat", 2, &of_apps).await,
        set(&world, "new", 2, &of_apps).await,
        removed(&world, "chat", &of_apps).await,
        adopted(&world, "chat", &of_apps).await,
        placed(&world, "app", None, &of_apps).await,
        placed(&world, "app", None, &of_pools).await,
        removed(&world, "chat", &of_pools).await,
    ] {
        assert!(is_forbidden(&refused), "{refused:?}");
    }

    set(&world, "chat", 2, &of_pools).await?;
    assert_eq!(
        all(&world).await?,
        [pool("chat", 2, Some("terraform-prod"), &["app"])]
    );
    Ok(())
}

#[sqlx::test]
async fn a_pool_from_a_file_is_changed_only_by_its_manager(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let other = key(&world, root, &wanted("somebody", &Ability::ALL, &[])).await?;
    let (first, other) = (by_key(&world, &first), by_key(&world, &other));
    let anna = world.cloud.by(root);
    set(&world, "chat", 2, &first).await?;
    taken(&world, &other, &["base"]).await?;

    for stranger in [&anna, &other, &By::System("test")] {
        for refused in [
            set(&world, "chat", 9, stranger).await,
            removed(&world, "chat", stranger).await,
        ] {
            assert!(
                matches!(refused, Err(ComponentError::Managed { ref name, .. }) if name == "chat"),
                "{refused:?}"
            );
        }
    }
    for (app, stranger) in [("app", &anna), ("base", &other)] {
        let refused = placed(&world, app, Some("chat"), stranger).await;
        assert!(
            matches!(refused, Err(ComponentError::Managed { .. })),
            "{refused:?}"
        );
    }
    set(&world, "hand-made", 1, &anna).await?;
    let untaken = set(&world, "hand-made", 2, &first).await;
    assert!(matches!(untaken, Err(ComponentError::NotTaken { .. })));
    let refused = placed(&world, "base", None, &first).await;
    assert!(matches!(refused, Err(ComponentError::Managed { .. })));
    Ok(())
}

#[sqlx::test]
async fn a_pool_with_the_app_of_somebody_else_is_not_removed(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let anna = world.cloud.by(root);
    set(&world, "chat", 1, &anna).await?;
    placed(&world, "base", Some("chat"), &anna).await?;
    taken(&world, &by_key(&world, &first), &["base"]).await?;

    let refused = removed(&world, "chat", &anna).await;

    assert!(
        matches!(refused, Err(ComponentError::Managed { ref name, .. }) if name == "base"),
        "{refused:?}"
    );
    assert_eq!(all(&world).await?, [pool("chat", 1, None, &["base"])]);
    Ok(())
}

#[sqlx::test]
async fn after_the_end_a_pool_comes_back_to_its_manager_only_when_allowed(
    db: PgPool,
) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (first, anna) = (by_key(&world, &first), world.cloud.by(root));
    let one = Ending::One(Owned::Pool("chat"));
    set(&world, "chat", 1, &first).await?;
    ended(&world, one, &anna).await?;
    set(&world, "chat", 4, &anna).await?;

    let refused = adopted(&world, "chat", &first).await;
    assert!(matches!(
        refused,
        Err(ComponentError::NeedsAllowance { .. })
    ));
    removed(&world, "chat", &anna).await?;
    let refused = set(&world, "chat", 1, &first).await;
    assert!(matches!(
        refused,
        Err(ComponentError::NeedsAllowance { .. })
    ));

    committed(&world.cloud, async |tx| {
        allow_again(tx, Owned::Pool("chat"), "terraform-prod", &anna).await
    })
    .await?;
    set(&world, "chat", 1, &first).await?;
    ended(&world, Ending::AllOf("terraform-prod"), &anna).await?;
    assert_eq!(all(&world).await?, [pool("chat", 1, None, &[])]);
    let refused = set(&world, "chat", 2, &first).await;
    assert!(matches!(refused, Err(ComponentError::NotTaken { .. })));
    Ok(())
}

#[sqlx::test]
async fn a_pool_made_by_hand_is_taken_over_only_by_a_key_that_may(db: PgPool) -> TestResult {
    let (world, _, root, may) = started(db).await?;
    let careful = NewKey {
        takes_over: false,
        ..wanted("careful", &Ability::ALL, &[])
    };
    let careful = key(&world, root, &careful).await?;
    set(&world, "chat", 1, &world.cloud.by(root)).await?;

    let refused = adopted(&world, "chat", &by_key(&world, &careful)).await;
    assert!(matches!(refused, Err(ComponentError::NeedsTakeover { .. })));
    let unknown = adopted(&world, "nobody", &by_key(&world, &may)).await;
    assert!(matches!(
        unknown,
        Err(ComponentError::Core(Error::NotFound))
    ));

    adopted(&world, "chat", &by_key(&world, &may)).await?;
    assert_eq!(
        all(&world).await?,
        [pool("chat", 1, Some("terraform-prod"), &[])]
    );
    Ok(())
}

#[sqlx::test]
async fn whoever_may_change_an_app_takes_it_out_of_a_managed_pool(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let anna = world.cloud.by(root);
    set(&world, "chat", 1, &anna).await?;
    placed(&world, "base", Some("chat"), &anna).await?;
    adopted(&world, "chat", &by_key(&world, &first)).await?;

    placed(&world, "base", None, &anna).await?;

    let empty = [pool("chat", 1, Some("terraform-prod"), &[])];
    assert_eq!(all(&world).await?, empty);
    let refused = placed(&world, "base", Some("chat"), &anna).await;
    assert!(
        matches!(refused, Err(ComponentError::Managed { ref name, .. }) if name == "chat"),
        "{refused:?}"
    );
    assert_eq!(all(&world).await?, empty);
    Ok(())
}

#[sqlx::test]
async fn pools_and_places_come_back_from_a_backup(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db).await?;
    let by = by_key(&world, &first);
    taken(&world, &by, &["base"]).await?;
    set(&world, "chat", 3, &by).await?;
    placed(&world, "base", Some("chat"), &by).await?;
    let before = all(&world).await?;
    assert_eq!(before.len(), 1);

    let target = restored(&world).await?;

    assert_eq!(all(&target).await?, before);
    Ok(())
}

#[sqlx::test]
async fn whoever_changes_a_pool_waits_for_the_apps_before_it_holds_the_pool(
    db: PgPool,
) -> TestResult {
    let (world, _, _, _) = started(db.clone()).await?;
    let by = By::System("test");
    set(&world, "chat", 1, &by).await?;

    for step in 0..3 {
        let mut apps = db.begin().await?;
        sqlx::query("SELECT scope FROM plugin_component_scopes FOR UPDATE")
            .fetch_all(&mut *apps)
            .await?;
        let looking = async {
            while !sqlx::query_scalar::<_, bool>(SOMEBODY_WAITS)
                .fetch_one(&db)
                .await?
            {
                tokio::task::yield_now().await;
            }
            let pool = "SELECT name FROM app_pools WHERE name = 'chat' FOR UPDATE NOWAIT";
            let free = sqlx::query(pool).fetch_one(&db).await.is_ok();
            apps.commit().await?;
            Ok::<bool, sqlx::Error>(free)
        };
        let changing = async {
            match step {
                0 => set(&world, "chat", 2, &by).await,
                1 => placed(&world, "app", Some("chat"), &by).await,
                _ => removed(&world, "chat", &by).await,
            }
        };

        let (changed, is_free) = tokio::join!(changing, looking);

        changed?;
        assert!(is_free?, "{step}");
    }
    Ok(())
}

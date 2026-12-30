use acloud_apps::ComponentError;
use acloud_apps::management::{
    Ending, Owned, Withdraw, adopt, allow_again, end, hand_back, managed, managed_from_sources,
    stop,
};
use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_people::managers::{Ability, NewKey};
use sqlx::PgPool;

use crate::managed::{OF_APPS, by_key, key, started, taken, wanted};
use crate::samples::source;
use crate::support::{TestResult, World, authority_of, spec};
use crate::who_may::turned;

#[sqlx::test]
async fn an_app_set_up_by_hand_is_taken_over_only_by_a_key_that_may(db: PgPool) -> TestResult {
    let (world, _, root, may) = started(db).await?;
    let careful = NewKey {
        takes_over: false,
        ..wanted("careful", &Ability::ALL, &[])
    };
    let careful = key(&world, root, &careful).await?;
    let by = by_key(&world, &careful);
    committed(&world.cloud, async |tx| {
        acloud_apps::registries::add(tx, &source(), &world.cloud.by(root)).await
    })
    .await?;

    for what in [Owned::App("base"), Owned::Source(&source().id)] {
        let refused = committed(&world.cloud, async |tx| adopt(tx, what, &by).await).await;
        assert!(
            matches!(refused, Err(ComponentError::NeedsTakeover { .. })),
            "{refused:?}"
        );
    }

    world.stage_by(spec("own"), &by).await?;
    assert!(is_managed(&world, "own").await?);
    taken(&world, &by_key(&world, &may), &["base"]).await
}

async fn is_managed(world: &World, app: &str) -> TestResult<bool> {
    let mut c = world.cloud.connection().await?;
    Ok(managed(&mut c).await?.contains_key(app))
}

#[sqlx::test]
async fn after_the_end_only_an_administrator_lets_the_same_manager_back(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    let again = key(&world, root, &wanted("terraform-prod", &Ability::ALL, &[])).await?;
    taken(&world, &by, &["base"]).await?;
    committed(&world.cloud, async |tx| {
        end(tx, Ending::One(Owned::App("base")), &anna).await
    })
    .await?;
    let back = async |by: &By<'_>| {
        committed(&world.cloud, async |tx| {
            adopt(tx, Owned::App("base"), by).await
        })
        .await
    };
    let allowed = async |by: &By<'_>| {
        committed(&world.cloud, async |tx| {
            allow_again(tx, "base", "terraform-prod", by).await
        })
        .await
    };

    for key in [&first, &again] {
        let refused = back(&by_key(&world, key)).await;
        assert!(
            matches!(refused, Err(ComponentError::NeedsAllowance { .. })),
            "{refused:?}"
        );
    }
    let itself = allowed(&by).await;
    assert!(matches!(
        itself,
        Err(ComponentError::Core(Error::Forbidden))
    ));
    allowed(&anna).await?;
    back(&by).await?;

    committed(&world.cloud, async |tx| {
        end(tx, Ending::AllOf("terraform-prod"), &anna).await
    })
    .await?;
    assert!(matches!(
        back(&by).await,
        Err(ComponentError::NeedsAllowance { .. })
    ));
    assert_eq!(world.audited("component.allow_management").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn an_app_removed_after_the_end_is_not_installed_again_by_the_same_manager(
    db: PgPool,
) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    world.stage_by(spec("own"), &by).await?;
    committed(&world.cloud, async |tx| {
        end(tx, Ending::One(Owned::App("own")), &anna).await
    })
    .await?;
    committed(&world.cloud, async |tx| {
        acloud_apps::uninstall(tx, "own", &anna).await
    })
    .await?;

    let refused = world.stage_by(spec("own"), &by).await;

    assert!(refused.is_err_and(|error| error.to_string().contains("ended the management of own")),);
    Ok(())
}

#[sqlx::test]
async fn a_key_for_named_apps_changes_no_sources(db: PgPool) -> TestResult {
    let (world, _, root, _) = started(db).await?;
    for ability in [Ability::WriteSources, Ability::WritePools] {
        let new = wanted("narrow", &[Ability::WriteApps, ability], &["app"]);
        let refused = key(&world, root, &new).await;
        assert!(refused.is_err(), "{ability}");
    }
    key(&world, root, &wanted("narrow", &OF_APPS, &["app"])).await?;
    Ok(())
}

#[sqlx::test]
async fn a_source_names_the_managed_apps_that_come_from_it(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    taken(&world, &by_key(&world, &first), &["base"]).await?;
    let from = acloud_apps::PluginRegistry {
        public_key_ed25519: authority_of("base").to_uppercase(),
        ..source()
    };
    committed(&world.cloud, async |tx| {
        acloud_apps::registries::add(tx, &from, &world.cloud.by(root)).await
    })
    .await?;

    let mut c = world.cloud.connection().await?;
    let named = managed_from_sources(&mut c).await?;

    assert_eq!(named.get(&from.id), Some(&vec!["base".to_owned()]));
    Ok(())
}

#[sqlx::test]
async fn an_emergency_outlives_the_management_and_every_manager(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    let other = key(&world, root, &wanted("somebody", &Ability::ALL, &[])).await?;
    taken(&world, &by, &["base"]).await?;
    for app in ["base", "middle"] {
        committed(&world.cloud, async |tx| {
            stop(tx, Withdraw::App(app), "leaks", &anna).await
        })
        .await?;
    }
    committed(&world.cloud, async |tx| {
        end(tx, Ending::AllOf("terraform-prod"), &anna).await
    })
    .await?;

    let by = by_key(&world, &other);
    taken(&world, &by, &["base", "middle"]).await?;
    let refused = turned(&world, true, &by).await;

    assert!(
        matches!(refused, Err(ComponentError::Stopped(_))),
        "{refused:?}"
    );
    let mut c = world.cloud.connection().await?;
    let found = managed(&mut c).await?;
    assert!(found.values().all(|app| app.stopped_at.is_some()));
    Ok(())
}

#[sqlx::test]
async fn an_emergency_outlives_the_removal_of_the_app(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let anna = world.cloud.by(root);
    let other = key(&world, root, &wanted("somebody", &Ability::ALL, &[])).await?;
    let by = by_key(&world, &other);
    world
        .stage_by(spec("own"), &by_key(&world, &first))
        .await?;
    committed(&world.cloud, async |tx| {
        stop(tx, Withdraw::App("own"), "leaks", &anna).await?;
        end(tx, Ending::One(Owned::App("own")), &anna).await
    })
    .await?;
    committed(&world.cloud, async |tx| {
        acloud_apps::uninstall(tx, "own", &anna).await
    })
    .await?;

    let refused = world.stage_by(spec("own"), &by).await;

    assert!(refused.is_err_and(|error| error.to_string().contains("own was switched off")));
    committed(&world.cloud, async |tx| hand_back(tx, "own", &anna).await).await?;
    world.stage_by(spec("own"), &by).await?;
    Ok(())
}

#[sqlx::test]
async fn the_database_keeps_sources_from_a_key_for_named_apps(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db).await?;
    let narrowed = sqlx::query("UPDATE app_manager_keys SET apps = '{app}' WHERE id = $1")
        .bind(first.id)
        .execute(&world.db)
        .await;
    assert!(narrowed.is_err());
    Ok(())
}

use acloud_apps::management::{Ending, Owned, Withdraw, adopt, allow_again, end, managed, stop};
use acloud_apps::{ComponentError, Cutover, Expected, To, Trust, switch};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_people::managers::Ability;
use sqlx::PgPool;

use crate::managed::{by_key, key, started, taken, wanted};
use crate::samples::source;
use crate::support::{Chain, SCOPE, STORE, TestResult, World, spec};

async fn back_to(world: &World, generation: i64, by: &By<'_>) -> Result<(), ComponentError> {
    let revision = {
        let mut c = world.cloud.connection().await?;
        acloud_apps::standing(&mut c, SCOPE).await?.revision
    };
    let (to, expected) = (To::Generation(generation), Expected::Revision(revision));
    committed(&world.cloud, async |tx| {
        switch(tx, SCOPE, to, expected, Cutover::Drain, by)
            .await
            .map(drop)
    })
    .await
}

async fn no_longer_connected(world: &World, chain: &Chain) -> TestResult {
    let next = world.stage(spec("app").version("2.0.0")).await?;
    world.activate(&[&next, &chain.middle, &chain.base]).await?;
    Ok(())
}

#[sqlx::test]
async fn a_key_brings_no_connection_back_by_switching_to_an_earlier_version(
    db: PgPool,
) -> TestResult {
    let (world, chain, root, _) = started(db).await?;
    no_longer_connected(&world, &chain).await?;
    let writes = wanted("terraform-prod", &[Ability::WriteApps], &[]);
    let writes = key(&world, root, &writes).await?;
    let by = by_key(&world, &writes);
    taken(&world, &by, &["app", "middle", "base"]).await?;

    let refused = back_to(&world, 1, &by).await;

    assert!(
        matches!(&refused, Err(ComponentError::NeedsApproval { what }) if what == "vendor:data/query"),
        "{refused:?}"
    );
    assert_eq!(world.active_generation(SCOPE).await?, Some(2));
    back_to(&world, 2, &by).await?;
    let approves = wanted(
        "terraform-prod",
        &[Ability::WriteApps, Ability::ApproveApps],
        &[],
    );
    let approves = key(&world, root, &approves).await?;
    back_to(&world, 1, &by_key(&world, &approves)).await?;
    assert!(world.provider_of(4, "middle", STORE).await?.is_some());
    Ok(())
}

#[sqlx::test]
async fn the_distrust_of_a_person_is_lifted_only_by_a_person(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    let from = source();
    let trusted = async |is_trusted: bool, by: &By<'_>| {
        committed(&world.cloud, async |tx| {
            acloud_apps::trust(tx, Trust::Registry(&from.id), is_trusted, by).await
        })
        .await
    };
    committed(&world.cloud, async |tx| {
        acloud_apps::registries::add(tx, &from, &anna).await
    })
    .await?;
    trusted(true, &anna).await?;
    trusted(false, &anna).await?;
    committed(&world.cloud, async |tx| {
        adopt(tx, Owned::Source(&from.id), &by).await
    })
    .await?;

    for whom in [
        Trust::Registry(&from.id),
        Trust::Authority(&from.public_key_ed25519),
    ] {
        let refused = committed(&world.cloud, async |tx| {
            acloud_apps::trust(tx, whom, true, &by).await
        })
        .await;
        assert!(
            matches!(&refused, Err(ComponentError::Distrusted { name }) if name == "Source"),
            "{refused:?}"
        );
    }

    committed(&world.cloud, async |tx| {
        end(tx, Ending::One(Owned::Source(&from.id)), &anna).await
    })
    .await?;
    trusted(true, &anna).await?;
    committed(&world.cloud, async |tx| {
        allow_again(tx, Owned::Source(&from.id), "terraform-prod", &anna).await?;
        adopt(tx, Owned::Source(&from.id), &by).await
    })
    .await?;
    trusted(false, &by).await?;
    trusted(true, &by).await?;
    Ok(())
}

#[sqlx::test]
async fn a_source_whose_management_ended_comes_back_only_after_an_allowance(
    db: PgPool,
) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    let from = source();
    committed(&world.cloud, async |tx| {
        acloud_apps::registries::add(tx, &from, &by).await
    })
    .await?;
    let back = async || {
        committed(&world.cloud, async |tx| {
            adopt(tx, Owned::Source(&from.id), &by).await
        })
        .await
    };
    let allowed = async |by: &By<'_>| {
        committed(&world.cloud, async |tx| {
            allow_again(tx, Owned::Source(&from.id), "terraform-prod", by).await
        })
        .await
    };

    for ending in [
        Ending::One(Owned::Source(&from.id)),
        Ending::AllOf("terraform-prod"),
    ] {
        committed(&world.cloud, async |tx| end(tx, ending, &anna).await).await?;
        let refused = back().await;
        assert!(
            matches!(refused, Err(ComponentError::NeedsAllowance { .. })),
            "{refused:?}"
        );
        assert!(allowed(&by).await.is_err());
        allowed(&anna).await?;
        back().await?;
    }
    Ok(())
}

#[sqlx::test]
async fn a_narrower_emergency_leaves_the_stop_of_the_whole_app(db: PgPool) -> TestResult {
    let (world, chain, root, first) = started(db).await?;
    let anna = world.cloud.by(root);
    taken(&world, &by_key(&world, &first), &["middle"]).await?;
    let reason = async || -> TestResult<Option<String>> {
        let mut c = world.cloud.connection().await?;
        let mut found = managed(&mut c).await?;
        Ok(found.remove("middle").and_then(|app| app.stopped_why))
    };
    for (what, why) in [
        (Withdraw::Connection(&chain.store), "too much"),
        (Withdraw::App("middle"), "leaks"),
        (Withdraw::Connection(&chain.store), "too much"),
    ] {
        committed(&world.cloud, async |tx| stop(tx, what, why, &anna).await).await?;
    }
    assert_eq!(reason().await?.as_deref(), Some("leaks"));
    committed(&world.cloud, async |tx| {
        stop(tx, Withdraw::App("middle"), "still leaks", &anna).await
    })
    .await?;
    assert_eq!(reason().await?.as_deref(), Some("still leaks"));
    Ok(())
}

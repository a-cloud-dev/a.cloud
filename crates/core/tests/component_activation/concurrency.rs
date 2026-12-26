use acloud_core::iam::By;
use acloud_core::plugins::{Activation, ComponentError, Cutover, ResolveError};
use sqlx::PgPool;

use crate::support::{SCOPE, STORE, TestResult, chain, world};

const CONTENDERS: usize = 16;

#[sqlx::test]
async fn concurrent_activations_have_exactly_one_winner(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let artifacts = chain.all().map(Clone::clone).to_vec();
    let expected_revision = world.plugins.generations.revision(SCOPE).await?;
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..CONTENDERS {
        let plugins = world.plugins.clone();
        let mut artifacts = artifacts.clone();
        artifacts.rotate_left(index % 3);
        tasks.spawn(async move {
            plugins
                .generations
                .activate(
                    &Activation {
                        scope: SCOPE,
                        artifacts: &artifacts,
                        expected_revision,
                        cutover: Cutover::Drain,
                    },
                    &By::System("test"),
                )
                .await
        });
    }
    let mut winners = 0;
    while let Some(outcome) = tasks.join_next().await {
        match outcome? {
            Ok(generation) => {
                assert_eq!(generation.generation, 1);
                winners += 1;
            }
            Err(ComponentError::Conflict { .. }) => {}
            Err(error) => return Err(error.into()),
        }
    }
    assert_eq!(winners, 1);
    assert_eq!(world.active_generation(SCOPE).await?, Some(1));
    Ok(())
}

#[sqlx::test]
async fn an_activation_racing_a_revocation_never_leaves_the_edge_usable(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let all = chain.all();
    let mut previous = 0;
    for round in 0..24 {
        world.approve(&chain.middle, STORE, &chain.base).await?;
        let revoke = async {
            if round % 2 == 0 {
                tokio::task::yield_now().await;
            }
            world.revoke(&chain.store).await
        };
        let (activated, revoked) = tokio::join!(world.activate(&all), revoke);
        revoked?;
        match activated {
            Ok(generation) => previous = generation.generation,
            Err(
                ComponentError::Conflict { .. }
                | ComponentError::Resolve(ResolveError::UnapprovedEdge { .. }),
            ) => {}
            Err(error) => return Err(error.into()),
        }
        assert_eq!(
            world.provider_of(previous, "middle", STORE).await?,
            None,
            "round {round}"
        );
    }
    Ok(())
}

#[sqlx::test]
async fn activations_racing_trust_and_enablement_neither_deadlock_nor_stay_live(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let authority = crate::support::authority_of("base");
    let all = chain.all();
    let mut previous = 0;
    for round in 0..12 {
        let change = async {
            if round % 2 == 0 {
                world
                    .plugins
                    .installer
                    .want("base", false, &By::System("test"))
                    .await
            } else {
                world
                    .plugins
                    .installer
                    .trust_authority(&authority, false, &By::System("test"))
                    .await
            }
        };
        let (activated, changed, again) =
            tokio::join!(world.activate(&all), change, world.activate(&all));
        changed?;
        for outcome in [activated, again] {
            match outcome {
                Ok(generation) => previous = previous.max(generation.generation),
                Err(ComponentError::Conflict { .. } | ComponentError::Resolve(_)) => {}
                Err(error) => return Err(error.into()),
            }
        }
        assert_eq!(world.provider_of(previous, "middle", STORE).await?, None);
        world
            .plugins
            .installer
            .want("base", true, &By::System("test"))
            .await?;
        world
            .plugins
            .installer
            .trust_authority(&authority, true, &By::System("test"))
            .await?;
    }
    Ok(())
}

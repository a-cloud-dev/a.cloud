use acloud_apps::{Change, ComponentError, Cutover, Expected, ResolveError, To, switch};
use acloud_base::Error;
use acloud_core::iam::By;
use sqlx::PgPool;

use crate::samples::{permitted, turned};
use crate::support::{SCOPE, STORE, TestResult, chain, world};
use crate::who_may::administrator;

const CONTENDERS: usize = 16;

#[sqlx::test]
async fn concurrent_activations_have_exactly_one_winner(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let artifacts = chain.all().map(Clone::clone).to_vec();
    let expected_revision = acloud_apps::standing(&mut *world.cloud.connection().await?, SCOPE)
        .await?
        .revision;
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..CONTENDERS {
        let base = world.cloud.base.clone();
        let mut artifacts = artifacts.clone();
        artifacts.rotate_left(index % 3);
        tasks.spawn(async move {
            let mut tx = base.begin();
            let to = To::Releases(&artifacts);
            let expected = Expected::Revision(expected_revision);
            let by = By::System("test");
            let generation = switch(&mut tx, SCOPE, to, expected, Cutover::Drain, &by).await?;
            tx.commit().await?;
            Ok::<_, ComponentError>(generation)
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
                world.turn("base", false).await
            } else {
                world.trust(&authority, false).await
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
        world.turn("base", true).await?;
        world.trust(&authority, true).await?;
    }
    Ok(())
}

#[sqlx::test]
async fn two_administrators_and_a_withdrawn_role_do_not_block_each_other(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let (ann, ben) = (
        world.cloud.by(administrator(&world, "ann").await?),
        administrator(&world, "ben").await?,
    );
    let by_ben = world.cloud.by(ben);
    for round in 0..20 {
        let is_admin = round % 2 == 0;
        let withdrawn = sqlx::query("UPDATE users SET is_admin = $2 WHERE id = $1")
            .bind(ben)
            .bind(is_admin)
            .execute(&world.db);
        let change = if is_admin {
            Change::Disconnect(&chain.query)
        } else {
            Change::Connect(&chain.query)
        };
        let (first, second, connected, third) = tokio::join!(
            turned(&world, is_admin, &ann),
            turned(&world, !is_admin, &by_ben),
            permitted(&world, change, &by_ben),
            withdrawn,
        );
        first?;
        third?;
        for changed in [second, connected] {
            assert!(
                matches!(
                    changed,
                    Ok(()) | Err(ComponentError::Core(Error::Forbidden))
                ),
                "{changed:?}"
            );
        }
    }
    Ok(())
}

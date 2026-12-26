use acloud_core::iam::By;
use acloud_core::plugins::{ComponentError, Cutover, Generation, ResolveError, Rollback};
use sqlx::PgPool;

use crate::support::{Chain, SCOPE, STORE, TestResult, World, authority_of, chain, spec, world};

pub async fn roll_back(world: &World, generation: i64) -> Result<Generation, ComponentError> {
    let expected_revision = world.plugins.generations.revision(SCOPE).await?;
    world
        .plugins
        .generations
        .roll_back(
            &Rollback {
                scope: SCOPE,
                generation,
                expected_revision,
                cutover: Cutover::Drain,
            },
            &By::System("test"),
        )
        .await
}

async fn two_generations(world: &World) -> TestResult<Chain> {
    let chain = chain(world).await?;
    world.activate(&chain.all()).await?;
    let next = world
        .stage(spec("base").version("1.1.0").offers(STORE))
        .await?;
    world.approve(&chain.middle, STORE, &next).await?;
    world.activate(&[&chain.app, &chain.middle, &next]).await?;
    Ok(chain)
}

#[sqlx::test]
async fn rollback_is_a_new_generation_with_the_earlier_content(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = two_generations(&world).await?;
    let restored = roll_back(&world, 1).await?;
    assert_eq!((restored.generation, restored.rollback_of), (3, Some(1)));
    assert_eq!(
        world.provider_of(3, "middle", STORE).await?,
        Some(chain.base.digest.clone())
    );
    assert_eq!(world.audited("component.rollback").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn rollback_fails_when_an_approval_or_trust_is_gone(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = two_generations(&world).await?;
    world.revoke(&chain.store).await?;
    assert!(matches!(
        roll_back(&world, 1).await,
        Err(ComponentError::Resolve(ResolveError::UnapprovedEdge { .. }))
    ));
    world.approve(&chain.middle, STORE, &chain.base).await?;
    let authority = authority_of("base");
    world
        .plugins
        .installer
        .trust_authority(&authority, false, &By::System("test"))
        .await?;
    assert!(matches!(
        roll_back(&world, 1).await,
        Err(ComponentError::Resolve(
            ResolveError::UntrustedArtifact { .. }
        ))
    ));
    assert_eq!(world.active_generation(SCOPE).await?, Some(2));
    assert!(matches!(
        roll_back(&world, 9).await,
        Err(ComponentError::UnknownGeneration { generation: 9 })
    ));
    Ok(())
}

#[sqlx::test]
async fn rollback_fails_when_an_optional_approval_of_that_generation_is_gone(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let app = world.stage(spec("app").wants(STORE)).await?;
    let base = world.stage(spec("base").offers(STORE)).await?;
    let edge = world.approve(&app, STORE, &base).await?;
    world.activate(&[&app, &base]).await?;
    world.activate(&[&app, &base]).await?;
    world.revoke(&edge).await?;
    assert!(matches!(
        roll_back(&world, 1).await,
        Err(ComponentError::Resolve(ResolveError::UnapprovedEdge { .. }))
    ));
    Ok(())
}

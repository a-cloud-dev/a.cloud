use acloud_core::plugins::{ComponentError, Cutover, ResolveError};
use sqlx::PgPool;

use crate::support::{QUERY, SCOPE, STORE, TestResult, authority_of, chain, spec, world};

#[sqlx::test]
async fn removing_an_approval_stops_every_generation_and_reapproving_restores_nothing(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    world.activate(&chain.all()).await?;
    world.revoke(&chain.store).await?;
    for generation in [1, 2] {
        assert_eq!(world.provider_of(generation, "middle", STORE).await?, None);
    }
    assert!(world.provider_of(2, "app", QUERY).await?.is_some());
    world.approve(&chain.middle, STORE, &chain.base).await?;
    assert_eq!(world.provider_of(2, "middle", STORE).await?, None);
    world.activate(&chain.all()).await?;
    assert!(world.provider_of(3, "middle", STORE).await?.is_some());
    assert_eq!(world.provider_of(2, "middle", STORE).await?, None);
    assert_eq!(world.audited("component.revoke_approval").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn disabling_and_reenabling_a_plugin_requires_a_new_activation(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    for plugin in ["base", "middle"] {
        world
            .plugins
            .set_component_desired_enabled(plugin, false, None)
            .await?;
        assert_eq!(world.provider_of(1, "middle", STORE).await?, None);
        assert!(matches!(
            world.activate(&chain.all()).await,
            Err(ComponentError::Resolve(ResolveError::DisabledPlugin { .. }))
        ));
        world
            .plugins
            .set_component_desired_enabled(plugin, true, None)
            .await?;
        assert_eq!(world.provider_of(1, "middle", STORE).await?, None);
        assert!(
            world
                .plugins
                .live_component(SCOPE, 1, plugin)
                .await?
                .is_none()
        );
    }
    world.activate(&chain.all()).await?;
    assert!(world.provider_of(2, "middle", STORE).await?.is_some());
    assert!(
        world
            .plugins
            .live_component(SCOPE, 2, "base")
            .await?
            .is_some()
    );
    Ok(())
}

#[sqlx::test]
async fn distrusting_and_retrusting_an_authority_requires_a_new_activation(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let authority = authority_of("base");
    world
        .plugins
        .set_component_authority(&authority, false, None)
        .await?;
    assert_eq!(world.provider_of(1, "middle", STORE).await?, None);
    assert!(world.provider_of(1, "app", QUERY).await?.is_some());
    assert!(matches!(
        world.activate(&chain.all()).await,
        Err(ComponentError::Resolve(
            ResolveError::UntrustedArtifact { .. }
        ))
    ));
    world
        .plugins
        .set_component_authority(&authority, true, None)
        .await?;
    assert_eq!(world.provider_of(1, "middle", STORE).await?, None);
    world.activate(&chain.all()).await?;
    assert!(world.provider_of(2, "middle", STORE).await?.is_some());
    assert_eq!(world.audited("component.distrust").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn a_draining_switch_lets_old_hops_finish_and_a_revoking_switch_does_not(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let next = world
        .stage(spec("base").version("1.1.0").offers(STORE))
        .await?;
    world.approve(&chain.middle, STORE, &next).await?;
    world.activate(&[&chain.app, &chain.middle, &next]).await?;
    assert!(world.provider_of(1, "middle", STORE).await?.is_some());
    world
        .activate_in(SCOPE, &[&chain.app, &chain.middle, &next], Cutover::Revoke)
        .await?;
    assert_eq!(world.provider_of(1, "middle", STORE).await?, None);
    assert!(world.provider_of(2, "middle", STORE).await?.is_some());
    assert!(world.provider_of(1, "app", QUERY).await?.is_some());
    assert_eq!(world.audited("component.revoke_edge").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn denied_hops_are_audited_once_per_window_and_only_for_declared_imports(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    world.revoke(&chain.store).await?;
    for attempt in 0..20 {
        assert_eq!(world.provider_of(1, "middle", STORE).await?, None);
        let invented = format!("vendor:data/invented{attempt}@1.0.0");
        assert_eq!(world.provider_of(1, "middle", &invented).await?, None);
    }
    assert_eq!(world.audited("component.deny_hop").await?, 1);
    Ok(())
}

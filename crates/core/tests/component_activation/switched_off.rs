use acloud_apps::{ArtifactRef, ComponentError, Cutover, Expected, ResolveError, To, Which};
use acloud_rights::{PROVIDER_OFF, Verdict};
use sqlx::PgPool;

use crate::support::{Chain, QUERY, SCOPE, STORE, TestResult, World, chain, spec, world};

async fn switch_off(world: &World, plugin: &str) -> TestResult {
    world.turn(plugin, false).await?;
    Ok(())
}

async fn serving(world: &World) -> TestResult<Chain> {
    let chain = chain(world).await?;
    world.activate(&chain.all()).await?;
    Ok(chain)
}

async fn is_live(world: &World, generation: i64, plugin: &str) -> TestResult<bool> {
    Ok(world.live_blob(generation, plugin).await?.is_some())
}

fn is_refused_as_off<T>(outcome: Result<T, ComponentError>, wanted: &str) -> bool {
    matches!(
        outcome,
        Err(ComponentError::Resolve(ResolveError::DisabledPlugin { plugin })) if plugin == wanted
    )
}

#[sqlx::test]
async fn a_member_stays_while_off_and_gets_nothing_new(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = serving(&world).await?;
    switch_off(&world, "base").await?;

    let other = world.stage(spec("other")).await?;
    let [app, middle, base] = chain.all();
    let kept = world.activate(&[app, middle, base, &other]).await?;
    assert!(kept.graph.order.contains(&chain.base));
    assert!(kept.graph.edges.iter().any(|edge| edge.provider == "base"));
    assert!(!is_live(&world, kept.generation, "base").await?);
    assert!(is_live(&world, kept.generation, "other").await?);
    assert_eq!(
        world.provider_of(kept.generation, "middle", STORE).await?,
        None
    );
    assert_eq!(
        world
            .verdict(SCOPE, kept.generation, "middle", STORE)
            .await?,
        Verdict::Unavailable(PROVIDER_OFF)
    );

    let consumer = world.stage(spec("consumer").needs(STORE)).await?;
    world.approve(&consumer, STORE, &chain.base).await?;
    let refused = world.activate(&[app, middle, base, &consumer]).await;
    assert!(is_refused_as_off(refused, "base"));

    let stranger = world.stage(spec("stranger")).await?;
    switch_off(&world, "stranger").await?;
    let refused = world.activate(&[app, middle, base, &stranger]).await;
    assert!(is_refused_as_off(refused, "stranger"));
    Ok(())
}

#[sqlx::test]
async fn turning_on_serves_again_without_another_step(db: PgPool) -> TestResult {
    let world = world(db)?;
    serving(&world).await?;
    switch_off(&world, "base").await?;
    world.turn("base", true).await?;
    let active = world
        .active_generation(SCOPE)
        .await?
        .ok_or("no generation")?;
    assert!(is_live(&world, active, "base").await?);
    assert!(world.provider_of(active, "middle", STORE).await?.is_some());
    Ok(())
}

#[sqlx::test]
async fn going_back_works_while_an_app_is_off(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = serving(&world).await?;
    let next: ArtifactRef = world
        .stage(spec("app").version("1.1.0").needs(QUERY))
        .await?;
    world.approve(&next, QUERY, &chain.middle).await?;
    world.activate(&[&next, &chain.middle, &chain.base]).await?;
    switch_off(&world, "app").await?;
    let revision = acloud_apps::standing(&mut *world.cloud.connection().await?, SCOPE)
        .await?
        .revision;
    let back = world
        .switch(
            SCOPE,
            To::Generation(1),
            Expected::Revision(revision),
            Cutover::Drain,
        )
        .await?;
    assert!(back.graph.order.contains(&chain.app));
    assert!(!is_live(&world, back.generation, "app").await?);
    Ok(())
}

#[sqlx::test]
async fn an_off_app_is_removed_unless_another_one_needs_it(db: PgPool) -> TestResult {
    let world = world(db)?;
    serving(&world).await?;
    let still_on = world.uninstall("app").await;
    assert!(still_on.is_err());

    switch_off(&world, "base").await?;
    let needed = world.uninstall("base").await;
    assert!(needed.is_err());

    switch_off(&world, "app").await?;
    world.uninstall("app").await?;
    assert!(
        acloud_apps::installed_app(&mut *world.cloud.connection().await?, "app")
            .await?
            .is_none()
    );
    let active =
        acloud_apps::generation(&mut *world.cloud.connection().await?, SCOPE, Which::Active)
            .await?
            .ok_or("no generation")?;
    assert!(
        active
            .graph
            .order
            .iter()
            .all(|member| member.plugin != "app")
    );
    assert!(!is_live(&world, active.generation, "base").await?);
    Ok(())
}

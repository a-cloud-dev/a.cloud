use acloud_core::iam::By;
use acloud_core::plugins::{ArtifactRef, ComponentError, PROVIDER_OFF, ResolveError, Verdict};
use sqlx::PgPool;

use crate::support::{Chain, QUERY, SCOPE, STORE, TestResult, World, chain, spec, world};

async fn switch_off(world: &World, plugin: &str) -> TestResult {
    world
        .plugins
        .installer
        .want(plugin, false, &By::System("test"))
        .await?;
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
    world
        .plugins
        .installer
        .turn_on("base", &By::System("test"))
        .await?;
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
    let revision = world.plugins.generations.revision(SCOPE).await?;
    let back = world
        .plugins
        .generations
        .roll_back(
            &acloud_core::plugins::Rollback {
                scope: SCOPE,
                generation: 1,
                expected_revision: revision,
                cutover: acloud_core::plugins::Cutover::Drain,
            },
            &By::System("test"),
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
    let still_on = world
        .plugins
        .installer
        .uninstall("app", &By::System("test"))
        .await;
    assert!(still_on.is_err());

    switch_off(&world, "base").await?;
    let needed = world
        .plugins
        .installer
        .uninstall("base", &By::System("test"))
        .await;
    assert!(needed.is_err());

    switch_off(&world, "app").await?;
    world
        .plugins
        .installer
        .uninstall("app", &By::System("test"))
        .await?;
    assert!(world.plugins.inventory.plugin("app").await?.is_none());
    let active = world
        .plugins
        .generations
        .active(SCOPE)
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

use acloud_core::iam::By;
use acloud_core::plugins::{
    self, ComponentArtifact, ComponentError, ComponentStaging, Cutover, Expected, ResolveError, To,
    Which,
};
use sqlx::PgPool;

use crate::support::{QUERY, SCOPE, STORE, TestResult, chain, spec, world};

#[sqlx::test]
async fn a_three_level_graph_activates_and_answers_each_hop(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    assert_eq!(world.active_generation(SCOPE).await?, None);
    let generation = world.activate(&chain.all()).await?;
    assert_eq!(generation.generation, 1);
    let order: Vec<&str> = generation
        .graph
        .order
        .iter()
        .map(|a| a.plugin.as_str())
        .collect();
    assert_eq!(order, ["base", "middle", "app"]);
    let active =
        plugins::generation(&mut *world.cloud.connection().await?, SCOPE, Which::Active).await?;
    assert_eq!(active.ok_or("no active generation")?, generation);
    let hop = world
        .hop(SCOPE, 1, "app", QUERY)
        .await?
        .ok_or("hop refused")?;
    assert_eq!(hop.provider, "middle");
    assert_eq!(hop.provider_digest, chain.middle.digest);
    assert_eq!(hop.provider_export, QUERY);
    assert_eq!(
        hop.provider_blob_hash,
        blake3::hash(b"middle@1.0.0").to_hex().as_str()
    );
    assert_eq!(
        world.provider_of(1, "middle", STORE).await?,
        Some(chain.base.digest.clone())
    );
    assert_eq!(world.provider_of(1, "app", STORE).await?, None);
    assert_eq!(world.provider_of(2, "app", QUERY).await?, None);
    assert_eq!(world.audited("component.activate").await?, 1);
    assert_eq!(world.audited("component.stage").await?, 3);
    assert_eq!(world.audited("component.approve").await?, 2);
    Ok(())
}

#[sqlx::test]
async fn a_diamond_shares_one_provider_and_optional_imports_may_stay_unbound(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let left = "vendor:data/left@1.0.0";
    let right = "vendor:data/right@1.0.0";
    let extra = "vendor:data/extra@1.0.0";
    let app = world
        .stage(spec("app").needs(left).needs(right).wants(extra))
        .await?;
    let b = world.stage(spec("b").offers(left).needs(STORE)).await?;
    let c = world.stage(spec("c").offers(right).needs(STORE)).await?;
    let d = world.stage(spec("d").offers(STORE)).await?;
    for (consumer, interface, provider) in [
        (&app, left, &b),
        (&app, right, &c),
        (&b, STORE, &d),
        (&c, STORE, &d),
    ] {
        world.approve(consumer, interface, provider).await?;
    }
    let generation = world.activate(&[&app, &b, &c, &d]).await?;
    assert_eq!(generation.graph.edges.len(), 4);
    for consumer in ["b", "c"] {
        assert_eq!(
            world.provider_of(1, consumer, STORE).await?,
            Some(d.digest.clone())
        );
    }
    assert_eq!(world.provider_of(1, "app", extra).await?, None);
    Ok(())
}

#[sqlx::test]
async fn one_provider_updates_alone_and_the_older_generation_drains(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let next = world
        .stage(spec("base").version("1.1.0").offers(STORE))
        .await?;
    world.approve(&chain.middle, STORE, &next).await?;
    let second = world.activate(&[&chain.app, &chain.middle, &next]).await?;
    assert_eq!(second.generation, 2);
    assert_eq!(
        world.provider_of(2, "middle", STORE).await?,
        Some(next.digest.clone())
    );
    assert_eq!(
        world.provider_of(1, "middle", STORE).await?,
        Some(chain.base.digest.clone())
    );
    Ok(())
}

#[sqlx::test]
async fn an_incompatible_update_keeps_the_earlier_generation_active(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let breaking = world
        .stage(
            spec("base")
                .version("2.0.0")
                .offers("vendor:data/store@2.0.0"),
        )
        .await?;
    let unapproved = world
        .activate(&[&chain.app, &chain.middle, &breaking])
        .await;
    assert!(
        matches!(
            unapproved,
            Err(ComponentError::Resolve(
                ResolveError::IncompatibleVersion { .. }
            ))
        ),
        "{unapproved:?}"
    );
    world.approve(&chain.middle, STORE, &breaking).await?;
    let approved = world
        .activate(&[&chain.app, &chain.middle, &breaking])
        .await;
    assert!(matches!(
        approved,
        Err(ComponentError::Resolve(
            ResolveError::IncompatibleVersion { .. }
        ))
    ));
    assert_eq!(world.active_generation(SCOPE).await?, Some(1));
    assert_eq!(
        world.provider_of(1, "middle", STORE).await?,
        Some(chain.base.digest.clone())
    );
    Ok(())
}

#[sqlx::test]
async fn a_stale_revision_or_unknown_artifact_changes_nothing(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let artifacts = chain.all().map(Clone::clone);
    let observed = plugins::standing(&mut *world.cloud.connection().await?, SCOPE)
        .await?
        .revision;
    let plan = world.plugins.generations.plan(SCOPE, &artifacts).await?;
    assert_eq!(plan.revision, observed);
    assert_eq!(plan.graph.edges.len(), 2);
    world.revoke(&chain.store).await?;
    world.approve(&chain.middle, STORE, &chain.base).await?;
    let stale = world
        .switch(
            SCOPE,
            To::Releases(&artifacts),
            Expected::Revision(observed),
            Cutover::Drain,
        )
        .await;
    assert!(matches!(stale, Err(ComponentError::Conflict { .. })));
    let mut ghost = chain.base.clone();
    ghost.digest = "f".repeat(64);
    assert!(matches!(
        world.activate(&[&chain.app, &chain.middle, &ghost]).await,
        Err(ComponentError::UnknownArtifact { .. })
    ));
    assert_eq!(world.active_generation(SCOPE).await?, None);
    Ok(())
}

#[sqlx::test]
async fn scopes_hold_their_own_approvals_generations_and_hops(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let elsewhere = world
        .activate_in("other", &chain.all(), Cutover::Drain)
        .await;
    assert!(matches!(
        elsewhere,
        Err(ComponentError::Resolve(ResolveError::UnapprovedEdge { .. }))
    ));
    assert!(world.hop("other", 1, "app", QUERY).await?.is_none());
    world
        .approve_in("other", &chain.app, QUERY, &chain.middle)
        .await?;
    world
        .approve_in("other", &chain.middle, STORE, &chain.base)
        .await?;
    world
        .activate_in("other", &chain.all(), Cutover::Drain)
        .await?;
    world.revoke(&chain.query).await?;
    assert_eq!(world.provider_of(1, "app", QUERY).await?, None);
    assert!(world.hop("other", 1, "app", QUERY).await?.is_some());
    Ok(())
}

#[sqlx::test]
async fn approvals_only_cover_declared_imports_of_staged_artifacts(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let undeclared = crate::support::edge(&chain.app, STORE, &chain.base);
    let outcome = world
        .plugins
        .permissions
        .approve(SCOPE, &undeclared, true, &By::System("test"))
        .await;
    assert!(matches!(outcome, Err(ComponentError::NotDeclared)));
    Ok(())
}

#[sqlx::test]
async fn staging_requires_a_trusted_authority_and_well_formed_interfaces(db: PgPool) -> TestResult {
    let world = world(db)?;
    let manifest = serde_json::json!({});
    let digest = "a".repeat(64);
    let blob = "b".repeat(64);
    let exports = vec![STORE.to_owned()];
    let mut staging = ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: "app",
            version: "1.0.0",
            digest: &digest,
            blob_hash: &blob,
            authority: "unknown",
        },
        manifest: &manifest,
        imports: &[],
        exports: &exports,
        migrations: &[],
        registry_id: None,
    };
    assert!(
        !world
            .plugins
            .installer
            .stage(&staging, &By::System("test"))
            .await?
    );
    assert!(
        plugins::installed_app(&mut *world.cloud.connection().await?, "app")
            .await?
            .is_none()
    );
    assert_eq!(world.audited("component.stage").await?, 0);
    let malformed = vec!["store".to_owned()];
    staging.exports = &malformed;
    assert!(
        world
            .plugins
            .installer
            .stage(&staging, &By::System("test"))
            .await
            .is_err()
    );
    staging.exports = &exports;
    world
        .plugins
        .installer
        .trust_authority("unknown", true, &By::System("test"))
        .await?;
    assert!(
        world
            .plugins
            .installer
            .stage(&staging, &By::System("test"))
            .await?
    );
    assert!(
        world
            .plugins
            .installer
            .stage(&staging, &By::System("test"))
            .await
            .is_err()
    );
    let identity = plugins::installed_app(&mut *world.cloud.connection().await?, "app").await?;
    assert!(identity.is_some_and(|plugin| !plugin.enabled));
    Ok(())
}

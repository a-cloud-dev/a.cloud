use acloud_base::Ask;
use acloud_base::audit::search;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use std::collections::BTreeMap;

use acloud_apps::{ArtifactRef, ComponentSubscription};
use acloud_base::audit::{Filter, Recorded};
use acloud_platform::{Claim, Work, WorkQueue};
use acloud_rights::Verdict;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, spec, world};

const GOODS: &str = "acme:stock/goods@1.0.0";
const FIELD: &str = "acme:stock/goods";
const SOON: i64 = i64::MAX / 4;

fn provides() -> Value {
    json!({
        "provides": [{
            "interface": FIELD, "reads": ["list", "find"], "changes": ["take"], "personal": true,
            "title": { "en": "Read and change the stock" }, "text": { "en": "Sees all goods" },
        }],
        "events": [{
            "interface": FIELD, "name": "goods.taken", "subject": "good",
            "text": { "en": "Learn when goods are taken", "de": "Erfahren, wenn etwas fehlt" },
        }],
    })
}

fn hears() -> Value {
    json!({ "subscriptions": [{ "source": FIELD, "name": "goods.taken" }] })
}

struct Stock {
    shop: ArtifactRef,
    first: ArtifactRef,
    second: ArtifactRef,
}

async fn stocked(world: &World) -> TestResult<Stock> {
    let stock = Stock {
        shop: world
            .stage(spec("shop").wants(GOODS).manifest(hears()))
            .await?,
        first: world
            .stage(spec("first").offers(GOODS).manifest(provides()))
            .await?,
        second: world
            .stage(spec("second").offers(GOODS).manifest(provides()))
            .await?,
    };
    Ok(stock)
}

fn listening(shop: &ArtifactRef) -> ComponentSubscription {
    ComponentSubscription {
        consumer: shop.plugin.clone(),
        consumer_digest: shop.digest.clone(),
        source: FIELD.to_owned(),
        name: "goods.taken".to_owned(),
        approved: true,
        text: None,
        sender: None,
        undeclared: false,
    }
}

async fn publish(world: &World, plugin: &str) -> TestResult {
    sqlx::query(
        "INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
         VALUES ($1, $1, $2, 'published', 'goods.taken', $3, 0, 0)",
    )
    .bind(SCOPE)
    .bind(plugin)
    .bind(json!({ "subject": { "kind": "good", "id": plugin } }))
    .execute(&world.db)
    .await?;
    Ok(())
}

async fn claimed(world: &World) -> TestResult<Vec<(String, String)>> {
    let running = BTreeMap::new();
    let claim = Claim {
        by: "worker-test",
        now: SOON,
        running: &running,
        per_plugin: 10,
        limit: 10,
        helped: &[],
    };
    let found = WorkQueue::new(world.db.clone()).claim(SCOPE, claim).await?;
    Ok(found
        .into_iter()
        .filter_map(|delivery| match delivery.work {
            Work::Event {
                source, subject_id, ..
            } => Some((source, subject_id)),
            _ => None,
        })
        .collect())
}

async fn heard(world: &World) -> TestResult<Vec<(String, String)>> {
    WorkQueue::new(world.db.clone()).fan_out(SCOPE).await?;
    claimed(world).await
}

async fn approvals(world: &World) -> TestResult<Vec<Recorded>> {
    let found = search(
        &mut *world.cloud.base.connection().await?,
        &Filter::default(),
        &Ask::first(100),
    )
    .await?
    .items;
    Ok(found
        .into_iter()
        .filter(|event| event.action == "component.approve")
        .collect())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn choosing_another_provider_replaces_the_earlier_one(db: PgPool) -> TestResult {
    let world = world(db)?;
    let stock = stocked(&world).await?;
    let members = [&stock.shop, &stock.first, &stock.second];
    world.approve(&stock.shop, GOODS, &stock.first).await?;
    let before = world.activate(&members).await?;
    assert_eq!(
        world.provider_of(before.generation, "shop", GOODS).await?,
        Some(stock.first.digest.clone())
    );

    world.approve(&stock.shop, GOODS, &stock.second).await?;
    let after = world.activate(&members).await?;

    assert_eq!(
        world.provider_of(after.generation, "shop", GOODS).await?,
        Some(stock.second.digest.clone())
    );
    let audited = approvals(&world).await?;
    let latest = audited
        .iter()
        .find(|event| event.details.get("provider").is_some_and(|p| p == "second"))
        .ok_or("no audit record")?;
    assert_eq!(latest.details["replaces"], "first");
    assert_eq!(latest.details["reads"], "list, find");
    assert_eq!(latest.details["changes"], "take");
    assert_eq!(latest.details["personal"], "true");
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_event_of_a_field_comes_only_from_the_connected_provider(db: PgPool) -> TestResult {
    let world = world(db)?;
    let stock = stocked(&world).await?;
    let members = [&stock.shop, &stock.first, &stock.second];
    let edge = world.approve(&stock.shop, GOODS, &stock.first).await?;
    committed(&world.cloud, async |tx| {
        acloud_apps::hear(tx, SCOPE, &listening(&stock.shop), &By::System("test")).await
    })
    .await?;
    world.activate(&members).await?;
    let shown = acloud_apps::subscriptions(
        &mut *world.cloud.connection().await?,
        SCOPE,
        std::slice::from_ref(&stock.shop),
    )
    .await?;
    assert!(shown[0].undeclared);
    let everybody = members.map(Clone::clone);
    let shown =
        acloud_apps::subscriptions(&mut *world.cloud.connection().await?, SCOPE, &everybody)
            .await?;
    assert_eq!(shown[0].sender.as_deref(), Some("first"));
    let text = shown[0].text.as_ref().ok_or("no sentence")?;
    assert_eq!(text["de"], "Erfahren, wenn etwas fehlt");

    publish(&world, "first").await?;
    publish(&world, "second").await?;
    assert_eq!(
        heard(&world).await?,
        [(FIELD.to_owned(), "first".to_owned())]
    );

    publish(&world, "first").await?;
    WorkQueue::new(world.db.clone()).fan_out(SCOPE).await?;
    world.revoke(&edge).await?;
    assert!(claimed(&world).await?.is_empty());
    publish(&world, "first").await?;
    assert!(heard(&world).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_missing_provider_is_unavailable_and_a_revoked_one_refused(db: PgPool) -> TestResult {
    let world = world(db)?;
    let stock = stocked(&world).await?;
    let alone = world.activate(&[&stock.shop]).await?;
    let missing = world
        .verdict(SCOPE, alone.generation, "shop", GOODS)
        .await?;
    assert!(matches!(missing, Verdict::Unavailable(_)), "{missing:?}");

    let edge = world.approve(&stock.shop, GOODS, &stock.first).await?;
    let bound = world.activate(&[&stock.shop, &stock.first]).await?;
    world.revoke(&edge).await?;
    let revoked = world
        .verdict(SCOPE, bound.generation, "shop", GOODS)
        .await?;
    assert!(matches!(revoked, Verdict::Refused(_)), "{revoked:?}");
    Ok(())
}

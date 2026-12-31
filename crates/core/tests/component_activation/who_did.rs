use acloud_apps::Change;
use acloud_base::Ctx;
use acloud_core::iam::By;
use sqlx::PgPool;

use crate::support::{TestResult, chain, world};
use crate::who_may::{administrator, client, everything};
use crate::who_may_race::{permitted, turned};

#[sqlx::test]
async fn what_an_administrator_does_with_apps_is_recorded_with_where_it_came_from(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let root = administrator(&world, "root").await?;
    let by = By::Person(Ctx::person(root, &world.cloud.iam), client());

    everything(&world, &chain, &by).await?;
    turned(&world, false, &by).await?;
    turned(&world, true, &by).await?;
    permitted(&world, Change::Disconnect(&chain.query), &by).await?;
    permitted(&world, Change::Connect(&chain.query), &by).await?;

    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT DISTINCT action, ip, user_agent FROM audit_events WHERE actor_id = $1 ORDER BY action",
    )
    .bind(root)
    .fetch_all(&world.db)
    .await?;
    let client = client();
    assert!(rows.len() >= 4, "{rows:?}");
    for (action, address, agent) in rows {
        assert_eq!(
            (address, agent),
            (client.address.clone(), client.agent.clone()),
            "{action}"
        );
    }
    Ok(())
}

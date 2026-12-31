use acloud_apps::{Change, ComponentError, turn};
use acloud_base::Error;
use acloud_core::iam::By;
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, chain, world};
use crate::who_may::administrator;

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

pub async fn turned(world: &World, is_on: bool, by: &By<'_>) -> Result<(), ComponentError> {
    let mut tx = world.cloud.base.begin();
    turn(&mut tx, "base", is_on, by).await?;
    Ok(tx.commit().await?)
}

pub async fn permitted(
    world: &World,
    change: Change<'_>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let mut tx = world.cloud.base.begin();
    acloud_apps::permit(&mut tx, SCOPE, change, by).await?;
    Ok(tx.commit().await?)
}

use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::capabilities::Capabilities;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_search::{BATCH, Cursor, MAX_PENDING, backlog};
use laravel::Application;
use laravel::console::{Console, clap, command};

const WAIT: Duration = Duration::from_secs(1);

#[derive(clap::Parser)]
#[command(
    name = "search:backfill",
    about = "Queue every existing file for the search index"
)]
pub(super) struct SearchBackfill;

async fn pending(cloud: &Cloud) -> laravel::Result<i64> {
    let mut connection = cloud.base.connection().await?;
    Ok(backlog(&mut connection).await?.pending)
}

#[command]
impl SearchBackfill {
    async fn handle(self, _app: &Application, console: &mut Console) -> laravel::Result<u8> {
        let cloud = laravel::resolve::<Cloud>().await?;
        let (mut cursor, mut total) = (Some(Cursor::default()), 0i64);
        while let Some(at) = cursor {
            while pending(&cloud).await? > MAX_PENDING {
                tokio::time::sleep(WAIT).await;
            }
            let step = cloud.search.backfill_step(at, BATCH).await?;
            total += step.queued;
            console.info(format!(
                "queued {} of {}, {total} in all",
                step.queued, step.source
            ));
            cursor = step.next;
        }
        let capabilities = Capabilities::new(cloud.db.clone());
        capabilities
            .request_reindex(DEFAULT_COMPONENT_SCOPE, DEFAULT_COMPONENT_SCOPE)
            .await
            .map_err(|error| laravel::Error::new(500, error))?;
        console.info(format!(
            "{total} items queued, run search:work or leave serve running"
        ));
        Ok(0)
    }
}

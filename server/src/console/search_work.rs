use std::sync::LazyLock;
use std::time::Duration;

use acloud_base::secret::random_token;
use acloud_core::Cloud;
use laravel::Application;
use laravel::console::{Console, clap, command};
use laravel::prelude::Inject;

const IDLE_POLL: Duration = Duration::from_secs(1);

static WORKER: LazyLock<String> = LazyLock::new(|| format!("search-{}", random_token(8)));

pub async fn search_work(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let report = cloud.search.work_if_waiting(&WORKER).await?;
    if !report.is_idle() {
        tracing::info!(
            done = report.done,
            failed = report.failed,
            embedded = report.embedded,
            "search index updated"
        );
    }
    Ok(())
}

#[derive(clap::Parser)]
#[command(
    name = "search:work",
    about = "Keep the search index current: claim outbox jobs, index them and embed new chunks"
)]
pub(super) struct SearchWork;

#[command(long_running)]
impl SearchWork {
    async fn handle(self, _app: &Application, console: &mut Console) -> laravel::Result<u8> {
        let cloud = laravel::resolve::<Cloud>().await?;
        let shutdown = console.trap_shutdown()?;
        console.info(format!("Search worker {} running", *WORKER));
        let stopped = async {
            shutdown.wait().await;
        };
        tokio::pin!(stopped);
        loop {
            tokio::select! {
                () = &mut stopped => return Ok(0),
                step = cloud.search.work_if_waiting(&WORKER) => {
                    let step = step?;
                    if step.is_idle() {
                        tokio::time::sleep(IDLE_POLL).await;
                    }
                }
            }
        }
    }
}

use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::jobs::Job;
use acloud_render::Protection;
use laravel::Application;
use laravel::console::{Console, clap, command};
use laravel::testing::MakesConsoleRequests;
use tokio::net::TcpListener;

use super::running;
use crate::config::set_runtime_override;
use crate::http::server::{self, ServeOptions};
use crate::services::{OWNER_CONNECTION, page_files, wait_for_connections};

const NOTICE: Duration = Duration::from_secs(5);

#[derive(clap::Parser)]
#[command(
    name = "serve",
    about = "Serve the application over HTTP/1.1 and h2c, WebDAV included"
)]
pub(super) struct Serve {
    #[arg(long)]
    roles: Option<String>,
    #[arg(long)]
    zone: Option<String>,
}

#[command(with_ticks)]
impl Serve {
    async fn handle(self, app: &Application, console: &mut Console) -> laravel::Result<u8> {
        set_runtime_override(self.roles, self.zone);
        if let Some(lack) = Protection::of_this_kernel().lack() {
            tracing::warn!("{lack}");
        }
        wait_for_connections();
        let cloud = laravel::resolve::<Cloud>().await?;
        if migrate(app, &cloud, console).await? != 0 {
            return Ok(1);
        }
        page_files::share_or_warn(&cloud.page_files).await;
        running::join(app, &cloud).await?;
        let served = answer(app, &cloud, console).await;
        running::leave(&cloud).await;
        served
    }
}

async fn answer(app: &Application, cloud: &Cloud, console: &mut Console) -> laravel::Result<u8> {
    let config = &app.config().server;
    let options = ServeOptions {
        max_connections: config.max_connections,
        header_timeout: *config.idle_timeout,
        shutdown_grace: *config.shutdown_timeout,
        idle_timeout: *config.idle_timeout,
    };
    let router = server::router(app, cloud);
    let serve = async {
        let listener = TcpListener::bind((config.host.as_str(), config.port)).await?;
        console.info(format!(
            "Server running at http://{}",
            listener.local_addr()?
        ));
        server::serve(listener, router, options, told_to_leave(cloud)).await?;
        Ok(0)
    };
    let served = crate::services::component_runtime::run(app, serve).await;
    cloud.iam.drain_refusals().await;
    served
}

async fn told_to_leave(cloud: &Cloud) {
    termination().await;
    cloud.servers.begin_to_leave();
    tokio::time::sleep(notice(cloud.servers.living())).await;
}

const fn notice(living: usize) -> Duration {
    if living > 1 { NOTICE } else { Duration::ZERO }
}

pub(super) async fn migrate(
    app: &Application,
    cloud: &Cloud,
    console: &mut Console,
) -> laravel::Result<u8> {
    let outcome = cloud
        .jobs
        .exclusive(Job::Migrations, true, async || {
            Ok(app
                .command_args([
                    "migrate",
                    "--force",
                    "--no-interaction",
                    "--database",
                    OWNER_CONNECTION,
                ])
                .await)
        })
        .await?;
    let Some(result) = outcome else {
        return Ok(1);
    };
    if result.exit_code() != 0 {
        console.error(result.error_output());
        return Ok(result.exit_code());
    }
    cloud.admit_server().await?;

    Ok(0)
}

async fn termination() {
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        () = terminate => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_server_with_others_beside_it_stops_later() {
        assert_eq!(notice(1), Duration::ZERO);
        assert_eq!(notice(2), NOTICE);
    }
}

use acloud_core::Cloud;
use acloud_core::jobs::Job;
use acloud_render::Protection;
use laravel::Application;
use laravel::console::{Console, clap, command};
use laravel::testing::MakesConsoleRequests;
use tokio::net::TcpListener;

use crate::config::set_runtime_override;
use crate::http::server::{self, ServeOptions};
use crate::services::OWNER_CONNECTION;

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
        let cloud = laravel::resolve::<Cloud>().await?;
        if migrate(app, &cloud, console).await? != 0 {
            return Ok(1);
        }
        let config = &app.config().server;
        let listener = TcpListener::bind((config.host.as_str(), config.port)).await?;
        console.info(format!(
            "Server running at http://{}",
            listener.local_addr()?
        ));
        let options = ServeOptions {
            max_connections: config.max_connections,
            header_timeout: *config.idle_timeout,
            shutdown_grace: *config.shutdown_timeout,
            idle_timeout: *config.idle_timeout,
        };
        let router = server::router(app, &cloud);
        let serve = async {
            server::serve(listener, router, options, termination()).await?;
            Ok(0)
        };
        let served = app
            .resolve::<crate::services::component_runtime::ComponentRuntime>()
            .await
            .run(app, serve)
            .await;
        cloud.iam.drain_refusals().await;
        served
    }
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

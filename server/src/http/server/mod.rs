mod address;
pub mod file_zone;
mod idle;
mod listener;
mod pace;
mod readiness;
mod served;
mod wrong_keys;

use acloud_core::Cloud;
use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto::Builder;
use hyper_util::server::graceful::GracefulShutdown;
use hyper_util::service::TowerToHyperService;
use laravel::Application;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tower::Service;

use address::Edge;
pub use address::{TrustedProxies, client_address};
use file_zone::FileZone;
pub use listener::ServeOptions;

use crate::config::{CloudConfig, ClusterConfig};
use crate::services::agent_tools;

pub fn router(app: &Application, cloud: &Cloud) -> Router {
    let app_url = app.config().app.url.clone();
    let cluster = app.config().section::<ClusterConfig>();
    let files = FileZone::of(app, cloud);
    let edge = Edge {
        proxies: TrustedProxies(app.config().section::<CloudConfig>().trusted_networks()),
        zone_header: cluster.zone_header.clone(),
    };
    let mut combined = Router::new();
    if cluster.has_any_role(&["dav", "files"]) {
        let discovery = served::Served::new(app, cloud);
        combined = combined.merge(acloud_nextcloud::dav::router_with(cloud.clone(), discovery));
    }
    if cluster.has_any_role(&["mcp", "ai"]) {
        combined = combined.merge(agent_routes(app, cloud, &app_url));
    }
    let mut combined = combined.fallback_service(app.clone().into_router());
    if cluster.has_any_role(&["dav", "files"]) {
        let doors = served::Served::new(app, cloud);
        combined = combined.layer(from_fn_with_state(doors, served::answer));
    }
    combined
        .layer(from_fn_with_state(
            cloud.clone(),
            readiness::refuse_when_leaving,
        ))
        .layer(from_fn_with_state(
            files,
            file_zone::keep_files_in_their_zone,
        ))
        .layer(from_fn_with_state(edge, address::stamp_client_address))
        .layer(axum::middleware::from_fn(fill_host_header))
}

fn agent_routes(app: &Application, cloud: &Cloud, url: &str) -> Router {
    let tools = agent_tools::installed(app);
    let zone = FileZone::of(app, cloud);
    acloud_mcp::router(cloud.clone(), url, Some(tools))
        .layer(from_fn_with_state(zone, file_zone::tell_the_zone))
        .layer(from_fn_with_state(cloud.clone(), wrong_keys::count_them))
}

pub async fn agent_router(app: &Application, url: &str) -> Router {
    let cloud = app.resolve::<Cloud>().await;
    agent_routes(app, &cloud, url)
}

pub async fn serve(
    listener: TcpListener,
    router: Router,
    options: ServeOptions,
    shutdown: impl Future<Output = ()>,
) -> std::io::Result<()> {
    let permits = Arc::new(Semaphore::new(options.max_connections));
    let graceful = GracefulShutdown::new();
    let mut make = router.into_make_service_with_connect_info::<SocketAddr>();
    let mut shutdown = std::pin::pin!(shutdown);

    while let Some((permit, stream, peer)) =
        listener::next_connection(&listener, &permits, shutdown.as_mut()).await?
    {
        let service = match make.call(peer).await {
            Ok(service) => service,
            Err(never) => match never {},
        };
        let gate = idle::Gate::default();
        let _ = stream.set_nodelay(true);
        let builder = connection_builder(options.header_timeout);
        let connection = builder.serve_connection_with_upgrades(
            TokioIo::new(idle::IdleReads::new(
                with_write_timeout(stream, options.idle_timeout),
                gate.clone(),
                options.idle_timeout,
            )),
            TowerToHyperService::new(idle::watched(gate, options.idle_timeout, service)),
        );
        let watched = graceful.watch(connection.into_owned());
        tokio::spawn(async move {
            let _ = watched.await;
            drop(permit);
        });
    }

    drop(listener);
    if tokio::time::timeout(options.shutdown_grace, graceful.shutdown())
        .await
        .is_err()
    {
        tracing::warn!("closing connections that outlived the shutdown grace period");
    }
    Ok(())
}

async fn fill_host_header(mut request: Request, next: Next) -> Response {
    if !request.headers().contains_key(header::HOST)
        && let Some(authority) = request.uri().authority().map(ToString::to_string)
        && let Ok(value) = HeaderValue::from_str(&authority)
    {
        request.headers_mut().insert(header::HOST, value);
    }

    next.run(request).await
}

const STREAM_WINDOW: u32 = 4 * 1024 * 1024;
const CONNECTION_WINDOW: u32 = 16 * 1024 * 1024;
const FRAME_BYTES: u32 = 1024 * 1024;
const SEND_BUFFER: usize = 1024 * 1024;
const MAX_STREAMS: u32 = 64;
const HTTP1_BUFFER: usize = 256 * 1024;

fn connection_builder(header_timeout: std::time::Duration) -> Builder<TokioExecutor> {
    let mut builder = Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(header_timeout)
        .max_buf_size(HTTP1_BUFFER);
    builder
        .http2()
        .timer(TokioTimer::new())
        .initial_stream_window_size(STREAM_WINDOW)
        .initial_connection_window_size(CONNECTION_WINDOW)
        .max_frame_size(FRAME_BYTES)
        .max_send_buf_size(SEND_BUFFER)
        .max_concurrent_streams(MAX_STREAMS);

    builder
}

fn with_write_timeout(
    stream: tokio::net::TcpStream,
    idle: std::time::Duration,
) -> std::pin::Pin<Box<tokio_io_timeout::TimeoutStream<tokio::net::TcpStream>>> {
    let mut stream = tokio_io_timeout::TimeoutStream::new(stream);
    stream.set_write_timeout(Some(idle));

    Box::pin(stream)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::middleware::from_fn;
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn http2_authority_becomes_the_host_header() {
        let router = Router::new()
            .fallback(|headers: axum::http::HeaderMap| async move {
                headers
                    .get("host")
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("none")
                    .to_owned()
            })
            .layer(from_fn(fill_host_header));
        let request = axum::http::Request::builder()
            .uri("https://cloud.example.test/")
            .body(Body::empty())
            .expect("request");

        let response = router.oneshot(request).await.expect("response");
        let bytes = http_body_util::BodyExt::collect(response.into_body())
            .await
            .expect("body")
            .to_bytes();

        assert_eq!(&bytes[..], b"cloud.example.test");
    }
}

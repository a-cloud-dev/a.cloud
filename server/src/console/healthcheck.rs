use laravel::Application;
use laravel::console::{Console, clap, command};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const HEALTHY: &[u8] = b"HTTP/1.0 200";

#[derive(clap::Parser)]
#[command(
    name = "healthcheck",
    about = "Exit with status 0 when the server answers on its own port"
)]
pub(super) struct Healthcheck;

#[command]
impl Healthcheck {
    async fn handle(self, app: &Application, console: &mut Console) -> laravel::Result<u8> {
        let server = &app.config().server;
        let host = match server.host.as_str() {
            "0.0.0.0" | "::" => "127.0.0.1",
            other => other,
        };
        let public_host = app
            .config()
            .app
            .url
            .split_once("://")
            .map_or("localhost", |(_, rest)| rest);
        match probe(host, server.port, public_host).await {
            Ok(true) => Ok(0),
            Ok(false) => {
                console.error("the server answered with an error");
                Ok(1)
            }
            Err(error) => {
                console.error(format!("the server is unreachable: {error}"));
                Ok(1)
            }
        }
    }
}

async fn probe(host: &str, port: u16, public_host: &str) -> std::io::Result<bool> {
    let mut stream = TcpStream::connect((host, port)).await?;
    let request = format!("GET /up HTTP/1.0\r\nHost: {public_host}\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut head = vec![0_u8; HEALTHY.len()];
    stream.read_exact(&mut head).await?;
    Ok(head == HEALTHY || head.starts_with(b"HTTP/1.1 200"))
}

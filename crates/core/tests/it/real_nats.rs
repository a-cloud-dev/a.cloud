use std::time::Duration;

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use acloud_core::events::{EventBus, EventEnvelope};
use sqlx::PgPool;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const WAITS: Duration = Duration::from_secs(20);
const CHANNEL: &str = "acloud_real";

fn setting(name: &str) -> String {
    std::env::var(name).expect("NATS_ADDRESS and NATS_LOGIN name the server to try")
}

async fn road(port: u16) -> Result<(u16, JoinHandle<()>)> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let port = listener.local_addr()?.port();
    let server = setting("NATS_ADDRESS");
    let road = tokio::spawn(async move {
        let mut open = tokio::task::JoinSet::new();
        while let Ok((mut near, _)) = listener.accept().await {
            let server = server.clone();
            open.spawn(async move {
                if let Ok(mut far) = TcpStream::connect(server).await {
                    let _ = tokio::io::copy_bidirectional(&mut near, &mut far).await;
                }
            });
        }
    });
    Ok((port, road))
}

fn bus(pool: &PgPool, login: &str, port: u16) -> Result<EventBus> {
    let address = format!("nats://{login}@127.0.0.1:{port}");
    Ok(EventBus::from_url(
        &EventBus::postgres(pool.clone()),
        Some(&address),
    )?)
}

async fn heard(events: &mut mpsc::Receiver<EventEnvelope>, wanted: &str) {
    let hearing = async {
        while let Some(event) = events.recv().await {
            if event.payload == wanted {
                return true;
            }
        }
        false
    };
    assert_eq!(timeout(WAITS, hearing).await, Ok(true), "{wanted:?}");
}

#[sqlx::test(migrations = false)]
#[ignore = "needs NATS_ADDRESS and NATS_LOGIN of a real server"]
async fn servers_hear_each_other_and_are_told_after_a_gap(pool: PgPool) -> Result<()> {
    let login = setting("NATS_LOGIN");
    let (port, open) = road(0).await?;
    let (one, other) = (bus(&pool, &login, port)?, bus(&pool, &login, port)?);
    let mut events = other.subscribe(CHANNEL).await?;
    other.publish(CHANNEL, "ready").await?;
    heard(&mut events, "ready").await;

    one.publish(CHANNEL, "first").await?;
    heard(&mut events, "first").await;

    open.abort();
    let _ = open.await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (_, _open) = road(port).await?;
    heard(&mut events, "").await;
    one.publish(CHANNEL, "second").await?;
    heard(&mut events, "second").await;
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "needs NATS_ADDRESS and NATS_LOGIN of a real server"]
async fn a_wrong_login_hears_nothing(pool: PgPool) -> Result<()> {
    let (port, _open) = road(0).await?;
    let right = bus(&pool, &setting("NATS_LOGIN"), port)?;
    let mut events = bus(&pool, "nobody:wrong", port)?.subscribe(CHANNEL).await?;
    right.publish(CHANNEL, "secret").await?;
    let heard = timeout(Duration::from_secs(3), events.recv()).await;
    assert!(!matches!(heard, Ok(Some(event)) if event.payload == "secret"));
    Ok(())
}

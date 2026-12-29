use std::future::Future;
use std::net::IpAddr;

tokio::task_local! {
    static RELAY: Option<IpAddr>;
}

pub async fn through<F: Future>(relay: Option<IpAddr>, work: F) -> F::Output {
    RELAY.scope(relay, work).await
}

#[must_use]
pub fn relay() -> Option<IpAddr> {
    RELAY.try_with(|relay| *relay).unwrap_or(None)
}

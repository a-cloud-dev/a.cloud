use std::net::SocketAddr;

use mail_send::{Credentials, SmtpClient};
use smtp_proto::EXT_START_TLS;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_rustls::TlsConnector;

use super::Outcome;
use super::config::{DeliveryConfig, Relay, RelayTls};
use super::route::Target;
use super::send::{Delivery, classify, reach, transaction};

pub async fn target(relay: &Relay) -> Result<Target, Outcome> {
    let addresses: Vec<_> = tokio::net::lookup_host((relay.host.as_str(), relay.port))
        .await
        .map_err(|error| {
            Outcome::Temporary(format!(
                "the relay {} could not be looked up: {error}",
                relay.host
            ))
        })?
        .map(|address| address.ip())
        .collect();
    if addresses.is_empty() {
        return Err(Outcome::Temporary(format!(
            "the relay {} has no address",
            relay.host
        )));
    }
    Ok(Target {
        host: relay.host.clone(),
        addresses,
    })
}

async fn logged_in<T: AsyncRead + AsyncWrite + Unpin>(
    mut client: SmtpClient<T>,
    config: &DeliveryConfig,
    relay: &Relay,
) -> Result<SmtpClient<T>, Outcome> {
    let capabilities = client
        .ehlo(&config.hostname)
        .await
        .map_err(|error| classify(&error))?;
    if let Some((username, password)) = &relay.login {
        let credentials = Credentials::new(username.as_str(), password.as_str());
        client
            .authenticate(&credentials, &capabilities)
            .await
            .map_err(|error| Outcome::Temporary(format!("the relay refused the login: {error}")))?;
    }
    Ok(client)
}

async fn send_over<T: AsyncRead + AsyncWrite + Unpin>(
    client: SmtpClient<T>,
    config: &DeliveryConfig,
    relay: &Relay,
    delivery: &Delivery<'_>,
) -> Result<Vec<Outcome>, Outcome> {
    let mut client = logged_in(client, config, relay).await?;
    let outcomes = transaction(&mut client, delivery).await;
    let _ = client.quit().await;
    Ok(outcomes)
}

async fn greeted<T: AsyncRead + AsyncWrite + Unpin>(
    client: &mut SmtpClient<T>,
) -> Result<(), Outcome> {
    let greeting = client.read().await.map_err(|error| classify(&error))?;
    if greeting.code == 220 {
        Ok(())
    } else {
        Err(Outcome::Temporary(format!(
            "{} {}",
            greeting.code, greeting.message
        )))
    }
}

pub async fn attempt(
    config: &DeliveryConfig,
    relay: &Relay,
    address: std::net::IpAddr,
    delivery: &Delivery<'_>,
) -> Result<Vec<Outcome>, Outcome> {
    let connector: TlsConnector = super::sts::connector(config).map_err(Outcome::Temporary)?;
    let client = reach(config, SocketAddr::new(address, relay.port)).await?;
    match relay.tls {
        RelayTls::Implicit => {
            let mut secure = client
                .into_tls(&connector, &relay.host)
                .await
                .map_err(|error| classify(&error))?;
            greeted(&mut secure).await?;
            send_over(secure, config, relay, delivery).await
        }
        RelayTls::StartTls => {
            let secure = upgraded(client, config, relay, &connector).await?;
            send_over(secure, config, relay, delivery).await
        }
    }
}

pub async fn probe(config: &DeliveryConfig, relay: &Relay) -> Result<(), String> {
    let found = target(relay).await.map_err(|outcome| describe(&outcome))?;
    let mut last = Outcome::Unreachable("the relay could not be reached".to_owned());
    for address in found.addresses {
        match connect(config, relay, address).await {
            Ok(()) => return Ok(()),
            Err(outcome) => last = outcome.after(last),
        }
    }
    Err(describe(&last))
}

fn describe(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Delivered => String::new(),
        Outcome::Unreachable(text) | Outcome::Temporary(text) | Outcome::Permanent(text) => {
            text.clone()
        }
    }
}

async fn signed_in<T: AsyncRead + AsyncWrite + Unpin>(
    client: SmtpClient<T>,
    config: &DeliveryConfig,
    relay: &Relay,
) -> Result<(), Outcome> {
    let client = logged_in(client, config, relay).await?;
    let _ = client.quit().await;
    Ok(())
}

async fn connect(
    config: &DeliveryConfig,
    relay: &Relay,
    address: std::net::IpAddr,
) -> Result<(), Outcome> {
    let connector: TlsConnector = super::sts::connector(config).map_err(Outcome::Temporary)?;
    let client = reach(config, SocketAddr::new(address, relay.port)).await?;
    match relay.tls {
        RelayTls::Implicit => {
            let mut secure = client
                .into_tls(&connector, &relay.host)
                .await
                .map_err(|error| classify(&error))?;
            greeted(&mut secure).await?;
            signed_in(secure, config, relay).await
        }
        RelayTls::StartTls => {
            let secure = upgraded(client, config, relay, &connector).await?;
            signed_in(secure, config, relay).await
        }
    }
}

async fn upgraded(
    mut plain: SmtpClient<tokio::net::TcpStream>,
    config: &DeliveryConfig,
    relay: &Relay,
    connector: &TlsConnector,
) -> Result<SmtpClient<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>, Outcome> {
    greeted(&mut plain).await?;
    let capabilities = plain
        .ehlo(&config.hostname)
        .await
        .map_err(|error| classify(&error))?;
    if !capabilities.has_capability(EXT_START_TLS) {
        return Err(Outcome::Temporary(
            "the relay does not offer STARTTLS, and the login is never sent unencrypted".to_owned(),
        ));
    }
    plain
        .start_tls(connector, &relay.host)
        .await
        .map_err(|error| classify(&error))
}

use std::net::{IpAddr, SocketAddr};

use mail_send::SmtpClient;
use mail_send::smtp::message::Parameters;
use smtp_proto::{EXT_START_TLS, Response};
use tokio::io::{AsyncRead, AsyncWrite};

use super::Outcome;
use super::config::DeliveryConfig;

pub struct Delivery<'a> {
    pub sender: &'a str,
    pub recipients: &'a [String],
    pub message: &'a [u8],
}

pub fn classify(error: &mail_send::Error) -> Outcome {
    match error {
        mail_send::Error::UnexpectedReply(Response { code, message, .. }) => {
            let text = format!("{code} {message}");
            if (500..600).contains(code) {
                Outcome::Permanent(text)
            } else {
                Outcome::Temporary(text)
            }
        }
        other => Outcome::Temporary(other.to_string()),
    }
}

pub async fn reach(
    config: &DeliveryConfig,
    address: SocketAddr,
) -> Result<SmtpClient<tokio::net::TcpStream>, Outcome> {
    SmtpClient::connect(address, config.connect_timeout)
        .await
        .map_err(|error| Outcome::Unreachable(error.to_string()))
}

pub fn normalize(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 16);
    let mut index = 0;
    while index < raw.len() {
        match raw[index] {
            b'\r' if raw.get(index + 1) == Some(&b'\n') => {
                out.extend_from_slice(b"\r\n");
                index += 2;
            }
            b'\r' | b'\n' => {
                out.extend_from_slice(b"\r\n");
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    if out.ends_with(b"\r\n") {
        out.truncate(out.len() - 2);
    }
    out
}

pub async fn transaction<T: AsyncRead + AsyncWrite + Unpin>(
    client: &mut SmtpClient<T>,
    delivery: &Delivery<'_>,
) -> Vec<Outcome> {
    let parameters = Parameters::default();
    if let Err(error) = client.mail_from(delivery.sender, &parameters).await {
        let outcome = classify(&error);
        return delivery
            .recipients
            .iter()
            .map(|_| outcome.clone())
            .collect();
    }
    let mut outcomes = Vec::with_capacity(delivery.recipients.len());
    let mut accepted = 0;
    for recipient in delivery.recipients {
        match client.rcpt_to(recipient, &parameters).await {
            Ok(()) => {
                accepted += 1;
                outcomes.push(Outcome::Delivered);
            }
            Err(error) => outcomes.push(classify(&error)),
        }
    }
    if accepted == 0 {
        return outcomes;
    }
    let body = normalize(delivery.message);
    if let Err(error) = client.data(&body).await {
        let failed = classify(&error);
        for outcome in &mut outcomes {
            if matches!(outcome, Outcome::Delivered) {
                *outcome = failed.clone();
            }
        }
    }
    outcomes
}

pub async fn attempt(
    config: &DeliveryConfig,
    host: &str,
    address: IpAddr,
    delivery: &Delivery<'_>,
    enforce: bool,
) -> Result<Vec<Outcome>, Outcome> {
    let target = SocketAddr::new(address, config.smtp_port);
    let mut client = reach(config, target).await?;
    let greeting = client.read().await.map_err(|error| classify(&error))?;
    if greeting.code != 220 {
        return Err(Outcome::Temporary(format!(
            "{} {}",
            greeting.code, greeting.message
        )));
    }
    let capabilities = client
        .ehlo(&config.hostname)
        .await
        .map_err(|error| classify(&error))?;
    if !capabilities.has_capability(EXT_START_TLS) {
        if enforce {
            return Err(Outcome::Temporary(
                "the policy of the domain requires TLS, which the server does not offer".to_owned(),
            ));
        }
        let outcomes = transaction(&mut client, delivery).await;
        let _ = client.quit().await;
        return Ok(outcomes);
    }
    let connector = if enforce {
        super::sts::connector(config).map_err(Outcome::Temporary)?
    } else {
        crate::tls::opportunistic_connector()
            .map_err(|error| Outcome::Temporary(error.to_string()))?
    };
    let mut secure = client
        .start_tls(&connector, host)
        .await
        .map_err(|error| classify(&error))?;
    secure
        .ehlo(&config.hostname)
        .await
        .map_err(|error| classify(&error))?;
    let outcomes = transaction(&mut secure, delivery).await;
    let _ = secure.quit().await;
    Ok(outcomes)
}

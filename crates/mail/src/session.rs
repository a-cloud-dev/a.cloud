use std::sync::Arc;
use std::time::Duration;

use acloud_outbound::{Policy, Refused};
use mail_send::smtp::message::Parameters;
use mail_send::{Credentials, SmtpClient};
use rustls::RootCertStore;
use rustls::pki_types::CertificateDer;
use smtp_proto::{EXT_START_TLS, Response};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::{Attempt, Reply};

const TLS_FROM_THE_START: u16 = 465;
const READY: u16 = 220;
const CONNECT: Duration = Duration::from_secs(20);
const WHOLE_SESSION: Duration = Duration::from_secs(240);

type Secure = SmtpClient<TlsStream<TcpStream>>;

pub(super) struct Session<'a> {
    pub host: &'a str,
    pub port: u16,
    pub greeting_name: &'a str,
    pub login: Option<(String, String)>,
    pub extra_roots: &'a [CertificateDer<'static>],
}

pub(super) struct Envelope<'a> {
    pub sender: &'a str,
    pub recipients: &'a [String],
    pub message: &'a [u8],
}

fn answered(error: &mail_send::Error) -> Reply {
    match error {
        mail_send::Error::UnexpectedReply(Response { code, message, .. }) => {
            let text = format!("{code} {message}");
            if (500..600).contains(code) {
                Reply::Refused(text)
            } else {
                Reply::Later(text)
            }
        }
        other => Reply::Later(other.to_string()),
    }
}

fn with_network_line_ends(raw: &[u8]) -> Vec<u8> {
    let lines: Vec<&[u8]> = raw
        .split(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .collect();
    let joined = lines.join(&b"\r\n"[..]);
    joined
        .strip_suffix(b"\r\n")
        .map(<[u8]>::to_vec)
        .unwrap_or(joined)
}

async fn dialled(policy: &Policy, host: &str, port: u16) -> Result<TcpStream, Reply> {
    policy
        .connect(host, port, CONNECT)
        .await
        .map_err(|refused| {
            Reply::Later(match refused {
                Refused::Unanswered => format!("{host} did not answer"),
                other => format!("{host} cannot be reached: {other}"),
            })
        })
}

impl Session<'_> {
    fn connector(&self) -> Result<TlsConnector, Reply> {
        let mut roots = RootCertStore::empty();
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        roots.add_parsable_certificates(self.extra_roots.iter().cloned());
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|error| Reply::Later(error.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(TlsConnector::from(Arc::new(config)))
    }

    async fn reach(&self) -> Result<SmtpClient<TcpStream>, Reply> {
        let policy = Policy::chosen_by_an_administrator();
        Ok(SmtpClient {
            stream: dialled(&policy, self.host, self.port).await?,
            timeout: CONNECT,
        })
    }

    async fn secured(&self) -> Result<Secure, Reply> {
        let connector = self.connector()?;
        let mut client = self.reach().await?;
        if self.port == TLS_FROM_THE_START {
            let mut secure = client
                .into_tls(&connector, self.host)
                .await
                .map_err(|error| answered(&error))?;
            ready(secure.read().await)?;
            return Ok(secure);
        }
        ready(client.read().await)?;
        let offered = client
            .ehlo(self.greeting_name)
            .await
            .map_err(|error| answered(&error))?;
        if !offered.has_capability(EXT_START_TLS) {
            return Err(Reply::Later(format!(
                "{} does not offer STARTTLS, and nothing is sent unencrypted",
                self.host
            )));
        }
        client
            .start_tls(&connector, self.host)
            .await
            .map_err(|error| answered(&error))
    }

    async fn exchange(&self, envelope: &Envelope<'_>) -> Result<Attempt, Reply> {
        let mut client = self.secured().await?;
        let offered = client
            .ehlo(self.greeting_name)
            .await
            .map_err(|error| answered(&error))?;
        if let Some((username, password)) = &self.login {
            let credentials = Credentials::new(username.as_str(), password.as_str());
            client
                .authenticate(&credentials, &offered)
                .await
                .map_err(|error| Reply::Later(format!("the login was refused: {error}")))?;
        }
        let attempt = deliver(&mut client, envelope).await?;
        let _ = client.quit().await;
        Ok(attempt)
    }

    pub(super) async fn send(&self, envelope: &Envelope<'_>) -> Result<Attempt, Reply> {
        timeout(WHOLE_SESSION, self.exchange(envelope))
            .await
            .unwrap_or_else(|_| Err(Reply::Later(format!("{} took too long", self.host))))
    }
}

fn ready(greeting: mail_send::Result<Response<String>>) -> Result<(), Reply> {
    let greeting = greeting.map_err(|error| answered(&error))?;
    if greeting.code == READY {
        Ok(())
    } else {
        Err(Reply::Later(format!(
            "{} {}",
            greeting.code, greeting.message
        )))
    }
}

async fn deliver(client: &mut Secure, envelope: &Envelope<'_>) -> Result<Attempt, Reply> {
    let parameters = Parameters::default();
    client
        .mail_from(envelope.sender, &parameters)
        .await
        .map_err(|error| answered(&error))?;
    let mut attempt = Vec::with_capacity(envelope.recipients.len());
    for recipient in envelope.recipients {
        attempt.push(match client.rcpt_to(recipient, &parameters).await {
            Ok(()) => Reply::Accepted,
            Err(error) => answered(&error),
        });
    }
    if !attempt.contains(&Reply::Accepted) {
        return Ok(attempt);
    }
    let Err(error) = client.data(with_network_line_ends(envelope.message)).await else {
        return Ok(attempt);
    };
    let failed = answered(&error);
    Ok(attempt
        .into_iter()
        .map(|reply| match reply {
            Reply::Accepted => failed.clone(),
            other => other,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use acloud_outbound::{Lookup, Policy};
    use async_trait::async_trait;
    use tokio::net::TcpListener;

    use super::{dialled, with_network_line_ends};
    use crate::Reply;

    #[derive(Default)]
    struct Turning(AtomicUsize);

    #[async_trait]
    impl Lookup for Turning {
        async fn lookup(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
            let is_first = self.0.fetch_add(1, Ordering::SeqCst) == 0;
            let address = if is_first {
                [127, 0, 0, 1]
            } else {
                [169, 254, 169, 254]
            };
            Ok(vec![IpAddr::from(address)])
        }
    }

    #[test]
    fn every_line_ends_the_way_the_network_expects() {
        assert_eq!(with_network_line_ends(b"a\nb\r\n\nc\n"), b"a\r\nb\r\n\r\nc");
    }

    #[tokio::test]
    async fn no_metadata_service_is_dialled_however_its_address_is_written() {
        let policy = Policy::chosen_by_an_administrator();
        for host in [
            "169.254.169.254",
            "fd00:ec2::254",
            "::ffff:169.254.169.254",
            "64:ff9b::a9fe:a9fe",
        ] {
            let refused = dialled(&policy, host, 25).await.err();
            let why = format!(
                "{host} cannot be reached: addresses on private or local networks are not accepted"
            );
            assert_eq!(refused, Some(Reply::Later(why)));
        }
    }

    #[tokio::test]
    async fn each_time_a_name_is_looked_up_the_answer_is_judged_anew() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let policy =
            Policy::chosen_by_an_administrator().looked_up_by(Arc::new(Turning::default()));

        let first = dialled(&policy, "relay.example", port).await;
        let second = dialled(&policy, "relay.example", port).await;

        assert_eq!(first.unwrap().peer_addr().unwrap().port(), port);
        assert!(second.is_err());
    }
}

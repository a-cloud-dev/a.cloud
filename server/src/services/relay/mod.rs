mod session;
mod transport;

use acloud_base::Result;
use acloud_core::Cloud;
use acloud_core::outgoing::{Attempt, OutgoingServer, Reply};
use rustls::pki_types::CertificateDer;

use crate::identity::vault;
use session::{Envelope, Session};

const MAX_PER_TICK: usize = 50;

#[derive(Clone)]
pub struct Relay {
    cloud: Cloud,
    greeting_name: String,
    extra_roots: Vec<CertificateDer<'static>>,
}

fn greeting_name(public_url: &str) -> String {
    url::Url::parse(public_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "localhost".to_owned())
}

impl Relay {
    pub fn new(cloud: Cloud, public_url: &str) -> Self {
        Self {
            cloud,
            greeting_name: greeting_name(public_url),
            extra_roots: Vec::new(),
        }
    }

    #[must_use]
    pub fn trusting(mut self, root: CertificateDer<'static>) -> Self {
        self.extra_roots.push(root);
        self
    }

    fn login(server: &OutgoingServer) -> std::result::Result<Option<(String, String)>, Reply> {
        let Some(sealed) = &server.password_sealed else {
            return Ok(None);
        };
        vault::open(sealed)
            .map(|password| Some((server.username.clone(), password)))
            .map_err(|_| Reply::Later("the stored password cannot be opened".to_owned()))
    }

    async fn hand_over(
        &self,
        server: &OutgoingServer,
        recipients: &[String],
        message: &[u8],
    ) -> Attempt {
        let sent = async {
            let session = Session {
                host: &server.host,
                port: server.port,
                greeting_name: &self.greeting_name,
                login: Self::login(server)?,
                extra_roots: &self.extra_roots,
            };
            let envelope = Envelope {
                sender: &server.sender,
                recipients,
                message,
            };
            session.send(&envelope).await
        };
        sent.await
            .unwrap_or_else(|reply| vec![reply; recipients.len()])
    }

    pub async fn send_due(&self) -> Result<usize> {
        let Some(server) = self.cloud.outgoing.server().await? else {
            return Ok(0);
        };
        for sent in 0..MAX_PER_TICK {
            let Some(due) = self.cloud.outgoing.claim().await? else {
                return Ok(sent);
            };
            let attempt = self.hand_over(&server, &due.waiting(), &due.content).await;
            self.cloud.outgoing.settle(due, attempt).await?;
        }
        Ok(MAX_PER_TICK)
    }
}

#[cfg(test)]
mod tests {
    use super::greeting_name;

    #[test]
    fn the_server_greets_with_the_name_of_its_address() {
        assert_eq!(
            greeting_name("https://cloud.example.org/x"),
            "cloud.example.org"
        );
        assert_eq!(greeting_name("nonsense"), "localhost");
    }
}

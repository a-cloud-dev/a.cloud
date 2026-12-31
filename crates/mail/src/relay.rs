use acloud_base::{Db, Result};
use rustls::pki_types::CertificateDer;

use crate::session::{Envelope, Session};
use crate::{Attempt, Reply, Server, claim, server, settle};

const MAX_PER_TICK: usize = 50;

#[derive(Clone)]
pub struct Relay {
    db: Db,
    greeting_name: String,
    open_password: fn(&str) -> Option<String>,
    extra_roots: Vec<CertificateDer<'static>>,
}

fn greeting_name(public_url: &str) -> String {
    url::Url::parse(public_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "localhost".to_owned())
}

impl Relay {
    pub fn new(db: Db, public_url: &str, open_password: fn(&str) -> Option<String>) -> Self {
        Self {
            db,
            greeting_name: greeting_name(public_url),
            open_password,
            extra_roots: Vec::new(),
        }
    }

    #[must_use]
    pub fn trusting(self, root: CertificateDer<'static>) -> Self {
        let extra_roots = [self.extra_roots, vec![root]].concat();
        Self {
            extra_roots,
            ..self
        }
    }

    fn login(&self, server: &Server) -> std::result::Result<Option<(String, String)>, Reply> {
        let Some(sealed) = &server.password_sealed else {
            return Ok(None);
        };
        let password = (self.open_password)(sealed)
            .ok_or_else(|| Reply::Later("the stored password cannot be opened".to_owned()))?;
        Ok(Some((server.username.clone(), password)))
    }

    async fn hand_over(&self, server: &Server, recipients: &[String], message: &[u8]) -> Attempt {
        let sent = async {
            let session = Session {
                host: &server.host,
                port: server.port,
                greeting_name: &self.greeting_name,
                login: self.login(server)?,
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

    async fn server(&self) -> Result<Option<Server>> {
        server(&mut *self.db.connection().await?).await
    }

    pub async fn send_now(&self, recipients: &[String], message: &[u8]) -> Result<Option<Attempt>> {
        let Some(server) = self.server().await? else {
            return Ok(None);
        };
        Ok(Some(self.hand_over(&server, recipients, message).await))
    }

    pub async fn send_due(&self, by: &str) -> Result<usize> {
        let Some(server) = self.server().await? else {
            return Ok(0);
        };
        for sent in 0..MAX_PER_TICK {
            let Some(due) = claim(&mut *self.db.connection().await?, by).await? else {
                return Ok(sent);
            };
            let attempt = self.hand_over(&server, &due.waiting(), &due.content).await;
            settle(&mut *self.db.connection().await?, &due, attempt).await?;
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

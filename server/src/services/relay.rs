use std::io;

use acloud_mail::{Relay, Reply};
use laravel::mail::{Email, SentMessage, Transport};

pub(super) struct ThroughRelay(pub(super) Relay);

fn failed(text: String) -> laravel::Error {
    laravel::Error::new(502, io::Error::other(text))
}

impl Transport for ThroughRelay {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients: Vec<String> = [email.to(), email.cc(), email.bcc()]
            .into_iter()
            .flatten()
            .map(|address| address.email().to_owned())
            .collect();
        let message = email.to_mime().await?;
        let sent = self.0.send_now(&recipients, &message).await?;
        let refused = sent
            .ok_or_else(|| failed("no mail server is set up".to_owned()))?
            .into_iter()
            .find_map(|reply| match reply {
                Reply::Accepted => None,
                Reply::Later(text) | Reply::Refused(text) => Some(failed(text)),
            });
        refused.map_or_else(|| Ok(SentMessage::default()), Err)
    }
}

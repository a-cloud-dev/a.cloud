use std::io;

use acloud_core::outgoing::Reply;
use laravel::mail::{Email, SentMessage, Transport};

use super::Relay;

fn failed(text: String) -> laravel::Error {
    laravel::Error::new(502, io::Error::other(text))
}

impl Transport for Relay {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let server = self
            .cloud
            .outgoing
            .server()
            .await?
            .ok_or_else(|| failed("no mail server is set up".to_owned()))?;
        let recipients: Vec<String> = [email.to(), email.cc(), email.bcc()]
            .into_iter()
            .flatten()
            .map(|address| address.email().to_owned())
            .collect();
        let message = email.to_mime().await?;
        let attempt = self.hand_over(&server, &recipients, &message).await;
        attempt
            .into_iter()
            .find_map(|reply| match reply {
                Reply::Accepted => None,
                Reply::Later(text) | Reply::Refused(text) => Some(failed(text)),
            })
            .map_or_else(|| Ok(SentMessage::default()), Err)
    }
}

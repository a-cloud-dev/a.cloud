use crate::rate::Rate;
use acloud_core::Cloud;
use acloud_core::mail::{AppendOptions, Appended, Flags, Role};
use acloud_core::secret::{random_token, unix_now};
use bytes::Bytes;

use super::compose::{Outgoing, build, validate};
use super::envelope::Envelope;
use crate::smtp::KeyOpener;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendError {
    NotYours,
    Throttled,
    Invalid(&'static str),
    Failed,
}

#[derive(Clone, Debug)]
pub struct SendReport {
    pub sent: Option<Appended>,
    pub failed: Vec<String>,
}

#[derive(Clone)]
pub struct Submission {
    pub(super) cloud: Cloud,
    hostname: String,
    pub(super) keys: KeyOpener,
    messages: Rate,
    recipients: Rate,
}

impl Submission {
    pub fn new(
        cloud: Cloud,
        hostname: &str,
        keys: KeyOpener,
        messages_per_hour: u32,
        recipients_per_hour: u32,
    ) -> Self {
        Self {
            messages: Rate::new(cloud.clone(), messages_per_hour),
            recipients: Rate::new(cloud.clone(), recipients_per_hour),
            cloud,
            hostname: hostname.to_ascii_lowercase(),
            keys,
        }
    }

    pub fn new_message_id(&self) -> String {
        format!("{}@{}", random_token(24).to_lowercase(), self.hostname)
    }

    pub fn now(&self) -> i64 {
        unix_now()
    }

    pub(super) async fn within_limits(&self, user_id: i64, count: usize) -> bool {
        let key = format!("web:{user_id}");
        if !self.messages.allows(&key).await || !self.recipients.allows(&key).await {
            return false;
        }
        self.messages.add(&key, 1).await;
        self.recipients.add(&key, count).await;
        true
    }

    pub(super) async fn owns(&self, user_id: i64, address: &str) -> Result<bool, SendError> {
        let owned = self
            .cloud
            .mail
            .addresses_of(user_id)
            .await
            .map_err(|_| SendError::Failed)?;
        Ok(owned
            .iter()
            .any(|a| format!("{}@{}", a.local_part, a.domain) == address))
    }

    pub async fn send(&self, user_id: i64, outgoing: &Outgoing) -> Result<SendReport, SendError> {
        if !self.owns(user_id, &outgoing.from.address).await? {
            return Err(SendError::NotYours);
        }
        validate(outgoing).map_err(|error| SendError::Invalid(error.0))?;
        let key = format!("web:{user_id}");
        let count = outgoing.to.len() + outgoing.cc.len() + outgoing.bcc.len();
        if !self.messages.allows(&key).await || !self.recipients.allows(&key).await {
            return Err(SendError::Throttled);
        }
        let delivered = build(outgoing, false).map_err(|error| SendError::Invalid(error.0))?;
        let stored = build(outgoing, true).map_err(|error| SendError::Invalid(error.0))?;
        let addresses: Vec<&str> = [&outgoing.to, &outgoing.cc, &outgoing.bcc]
            .into_iter()
            .flatten()
            .map(|person| person.address.as_str())
            .collect();
        let envelope = Envelope {
            from: &outgoing.from.address,
            message_id: &outgoing.message_id,
            recipients: &addresses,
            outbox: None,
        };
        let routed = self.route(user_id, &envelope, &delivered).await?;
        let failed = routed.refused;
        self.messages.add(&key, 1).await;
        self.recipients.add(&key, count).await;
        let sent = self.mailbox(user_id, Role::Sent).await?;
        let flags = Flags::seen();
        let appended = self
            .cloud
            .mail
            .append(user_id, sent, Bytes::from(stored), options(flags))
            .await
            .map_err(|_| SendError::Failed)?;
        Ok(SendReport {
            sent: Some(appended),
            failed,
        })
    }

    pub(super) async fn mailbox(&self, user_id: i64, role: Role) -> Result<i64, SendError> {
        self.cloud
            .mail
            .mailbox_by_role(user_id, role)
            .await
            .map(|mailbox| mailbox.id)
            .map_err(|_| SendError::Failed)
    }
}

pub(super) fn options(flags: Flags) -> AppendOptions {
    AppendOptions {
        flags,
        internal_date: None,
    }
}

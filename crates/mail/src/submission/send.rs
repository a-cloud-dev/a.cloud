use crate::rate::Rate;
use acloud_core::Cloud;
use acloud_core::mail::{
    AppendOptions, Appended, DeliveryOptions, Flags, NewQueued, RecipientOutcome, Role,
};
use acloud_core::secret::{random_token, unix_now};
use bytes::Bytes;

use super::compose::{Outgoing, build, validate};
use crate::outbound::dkim::{self, Signing};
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
    cloud: Cloud,
    hostname: String,
    keys: KeyOpener,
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

    async fn owns(&self, user_id: i64, address: &str) -> Result<bool, SendError> {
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
        let failed = self
            .route(user_id, outgoing, &addresses, &delivered)
            .await?;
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

    async fn mailbox(&self, user_id: i64, role: Role) -> Result<i64, SendError> {
        self.cloud
            .mail
            .mailbox_by_role(user_id, role)
            .await
            .map(|mailbox| mailbox.id)
            .map_err(|_| SendError::Failed)
    }

    async fn route(
        &self,
        user_id: i64,
        outgoing: &Outgoing,
        addresses: &[&str],
        raw: &[u8],
    ) -> Result<Vec<String>, SendError> {
        let mut locals: Vec<(i64, &str)> = Vec::new();
        let mut remotes: Vec<String> = Vec::new();
        for address in addresses {
            match self.cloud.mail.resolve_recipient(address).await {
                Ok(Some(user)) => locals.push((user, address)),
                Ok(None) => remotes.push((*address).to_owned()),
                Err(_) => return Err(SendError::Failed),
            }
        }
        let mut failed = Vec::new();
        if !locals.is_empty() {
            failed = self.deliver_local(user_id, outgoing, &locals, raw).await?;
        }
        if !remotes.is_empty() {
            self.enqueue(user_id, outgoing, remotes, raw).await?;
        }
        Ok(failed)
    }

    async fn deliver_local(
        &self,
        user_id: i64,
        outgoing: &Outgoing,
        locals: &[(i64, &str)],
        raw: &[u8],
    ) -> Result<Vec<String>, SendError> {
        let mut users: Vec<i64> = locals.iter().map(|(user, _)| *user).collect();
        users.sort_unstable();
        users.dedup();
        let mut stored = format!("Return-Path: <{}>\r\n", outgoing.from.address).into_bytes();
        stored.extend_from_slice(raw);
        let options = DeliveryOptions {
            key: Some(format!("web:{user_id}:{}", outgoing.message_id)),
            role: Some(Role::Inbox),
            ..DeliveryOptions::default()
        };
        let report = self
            .cloud
            .mail
            .deliver_with(&users, Bytes::from(stored), &options)
            .await
            .map_err(|_| SendError::Failed)?;
        let mut failed = Vec::new();
        for (user, outcome) in &report.recipients {
            if matches!(
                outcome,
                RecipientOutcome::Rejected
                    | RecipientOutcome::QuotaExceeded
                    | RecipientOutcome::Temporary
            ) {
                failed.extend(
                    locals
                        .iter()
                        .filter(|(id, _)| id == user)
                        .map(|(_, address)| (*address).to_owned()),
                );
            }
        }
        Ok(failed)
    }

    async fn enqueue(
        &self,
        user_id: i64,
        outgoing: &Outgoing,
        remotes: Vec<String>,
        raw: &[u8],
    ) -> Result<(), SendError> {
        let domain = outgoing
            .from
            .address
            .rsplit_once('@')
            .map(|(_, domain)| domain.to_owned())
            .unwrap_or_default();
        let signed = match dkim::sign(&self.cloud, &self.keys, &domain, raw).await {
            Signing::Signed(signed) => signed,
            Signing::NoKey | Signing::Failed(_) => raw.to_vec(),
        };
        self.cloud
            .mail
            .enqueue(NewQueued {
                user_id: Some(user_id),
                envelope_from: outgoing.from.address.clone(),
                recipients: remotes,
                raw: Bytes::from(signed),
                dsn_needed: true,
            })
            .await
            .map(|_| ())
            .map_err(|_| SendError::Failed)
    }
}

fn options(flags: Flags) -> AppendOptions {
    AppendOptions {
        flags,
        internal_date: None,
    }
}

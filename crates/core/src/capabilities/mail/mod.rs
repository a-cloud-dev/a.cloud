mod blocks;
mod changes;
mod compose;
mod content;
mod display;
mod drafts;
mod list;
mod mailboxes;
mod organize;
mod picture_cache;
mod pictures;
mod quoting;
mod settings;
mod submit;
mod written;

pub use changes::{MailChanges, ThreadChange};
pub use content::{MailMessage, MailPart};
pub use display::{MailAddresses, MailDisplay};
pub use drafts::{MailAttachment, MailDraft, MailSource};
pub use list::{MailHeader, MailQuery, MailThread, ThreadPage};
pub use mailboxes::MailMailbox;
pub use organize::{Marks, Selection};
pub use pictures::MailView;
pub use settings::{MailAction, MailRule, MailVacation};
pub use submit::{MailIdentity, SendRequest, Submitted};

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::mail::{Mail, parse_address};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAddressee {
    pub name: String,
    pub address: String,
}

fn number(id: &str) -> CapabilityResult<i64> {
    id.parse().map_err(|_| CapabilityError::NotFound)
}

fn numbers(ids: &[String], most: usize) -> CapabilityResult<Vec<i64>> {
    if ids.len() > most {
        return Err(CapabilityError::Limit(format!("at most {most} at once")));
    }
    ids.iter().map(|id| number(id)).collect()
}

fn canonical(address: &str) -> CapabilityResult<String> {
    Ok(parse_address(address)?.canonical())
}

impl Capabilities {
    pub fn with_mail(self, mail: Mail) -> Self {
        Self {
            mail: Some(mail),
            ..self
        }
    }

    async fn owner(&self, invocation: &Invocation) -> CapabilityResult<(i64, &Mail)> {
        let user = self.require_user(invocation).await?;
        let mail = self.mail.as_ref().ok_or(CapabilityError::Unavailable)?;
        Ok((user, mail))
    }
}

mod compose;
mod send;
pub(crate) mod wire;
mod written;

pub use compose::{MailAddressee, MailAttachment, MailDraft};
pub use send::{MailIdentity, SendRequest, Submitted};

use crate::AppBlobs;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};
use sqlx::PgPool;

#[derive(Clone)]
pub struct OutgoingMail {
    db: PgPool,
    blobs: AppBlobs,
}

impl OutgoingMail {
    pub(crate) const fn new(db: PgPool, blobs: AppBlobs) -> Self {
        Self { db, blobs }
    }
}

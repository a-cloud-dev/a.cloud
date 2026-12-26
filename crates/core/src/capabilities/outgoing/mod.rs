mod compose;
mod send;
mod written;

pub use compose::{MailAddressee, MailAttachment, MailDraft};
pub use send::{MailIdentity, SendRequest, Submitted};

use super::{AppBlobs, CapabilityError, CapabilityResult, Invocation};
use sqlx::PgPool;

#[derive(Clone)]
pub struct OutgoingMail {
    db: PgPool,
    blobs: AppBlobs,
}

impl OutgoingMail {
    pub(super) const fn new(db: PgPool, blobs: AppBlobs) -> Self {
        Self { db, blobs }
    }
}

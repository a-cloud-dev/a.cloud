mod compose;
mod send;
pub(crate) mod wire;
mod written;

pub use compose::{MailAddressee, MailAttachment, MailDraft};
pub use send::{MailIdentity, SendRequest, Submitted};

use crate::AppBlobs;
use acloud_core::capabilities::{CapabilityError, CapabilityResult, Invocation};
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

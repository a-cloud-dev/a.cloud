mod address;
mod append;
mod changes;
mod copy;
mod deliver;
mod destinations;
mod dkim_retired;
mod domains;
mod expunge;
mod flags;
mod lock;
mod mailbox_status;
mod mailboxes;
mod messages;
mod notify;
mod outbox;
mod queue;
mod queue_stats;
mod queue_work;
mod rates;
mod raw;
mod relay;
mod rules;
mod search;
mod sequence;
mod sts;
mod summary;
mod threads;
mod vacation;

use sqlx::PgPool;

use crate::files::Files;

pub use address::{
    MAX_ADDRESS_BYTES, MAX_DOMAIN_BYTES, MAX_LOCAL_BYTES, ParsedAddress, parse_address,
};
pub use append::{AppendOptions, Appended};
pub use changes::{Changes, ExpungedUid};
pub use copy::Transferred;
pub use deliver::{
    DeliveryOptions, DeliveryReport, MAX_MESSAGE_BYTES, MAX_RECIPIENTS, RecipientOutcome,
};
pub use destinations::{BACKOFF_AFTER_FAILURES, DestinationState, destination_delay};
pub use dkim_retired::{DKIM_OVERLAP_SECONDS, RetiredDkim};
pub use domains::{AddressKind, Domain, MailAddress};
pub use expunge::Expunged;
pub use flags::{FlagOp, Flags, StoreOutcome, Updated};
pub use mailbox_status::MailboxStatus;
pub use mailboxes::{Mailbox, Role};
pub use messages::MailboxMessage;
pub use notify::{MailChange, MailListener};
pub use outbox::{Due, Posted};
pub use queue::{
    DSN_RETENTION_SECONDS, MAX_QUEUE_RECIPIENTS, NewQueued, QUEUE_LIFETIME_SECONDS, QueueItem,
    QueueRecipient, RecipientState,
};
pub use queue_stats::QueueStats;
pub use relay::RelaySettings;
pub use rules::{NewRule, Rule};
pub use search::{Order, Query, ThreadSummary};
pub use sequence::{SeqRange, UidRange};
pub use sts::StsPolicy;
pub use vacation::Vacation;

pub const NOTIFY_CHANNEL: &str = "mail";

#[derive(Clone)]
pub struct Mail {
    pub(crate) db: PgPool,
    pub(crate) files: Files,
}

impl Mail {
    pub(crate) const fn new(db: PgPool, files: Files) -> Self {
        Self { db, files }
    }
}

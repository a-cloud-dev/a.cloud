mod compose;
mod send;
mod written;

pub use compose::{MailAddressee, MailAttachment, MailDraft};
pub use send::{MailIdentity, SendRequest, Submitted};

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

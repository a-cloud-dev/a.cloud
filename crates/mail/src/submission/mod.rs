mod compose;
mod envelope;
mod markup;
mod outbox;
mod send;

pub use compose::{Attachment, ComposeError, Outgoing, Recipient, build, recipient, validate};
pub use markup::{to_html, to_plain};
pub use send::{SendError, SendReport, Submission};

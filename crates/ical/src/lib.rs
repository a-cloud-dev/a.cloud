pub mod card;
mod contact;
mod error;
mod line;
mod node;

pub use contact::{Address, ContactFields, LabeledValue};
pub use error::{Error, Result};
pub use line::{Prop, escape, unescape};
pub use node::{Item, MAX_DEPTH, MAX_FEED_LINES, MAX_LINES, Node, parse, parse_feed, parse_root};

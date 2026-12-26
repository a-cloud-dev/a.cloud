mod provider;
mod switch;

pub use provider::NextcloudServiceProvider;
pub use switch::{closed_while_off, is_closed, is_ours, while_on};

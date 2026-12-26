mod avatars;
mod config;
pub mod dav;
mod errors;
mod guard;
mod handlers;
mod ocs;
mod previews;
mod provider;
mod routes;
mod switch;
mod version;

pub use errors::is_ocs;
pub use guard::{AppPasswords, Client, basic_credentials};
pub use ocs::Ocs;
pub use previews::{Painted, Previews, Wanted};
pub use provider::NextcloudServiceProvider;
pub use switch::{closed_while_off, is_closed, is_ours};

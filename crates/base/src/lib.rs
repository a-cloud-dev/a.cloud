mod attempts;
mod client_body;
mod ctx;
mod db;
pub mod error;
mod notices;
mod page;
pub mod secret;
mod settings;

pub use attempts::{Attempt, attempt, forgive};
pub use client_body::{BrokenBody, client_body, read_failure};
pub use ctx::{Actor, Ctx, Gate, Keys, Lens};
pub use db::{Db, Tx};
pub use error::{Error, Result};
pub use notices::{Notice, notify};
pub use page::{Ask, Cursor, Page, Place, only};
pub use settings::{set_settings, settings};

fn unmoved<A, T>(_: A) -> Result<T> {
    Err(Error::Busy)
}

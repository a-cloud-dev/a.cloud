mod attempts;
mod ctx;
mod db;
mod error;
mod notices;
mod page;
mod settings;

pub use attempts::{Attempt, attempt, forgive};
pub use ctx::{Actor, Ctx, Gate, Keys, Lens};
pub use db::{Db, Tx};
pub use error::{BrokenBody, Error, Result};
pub use notices::{Notice, notify};
pub use page::{Ask, Cursor, Page, Place, only};
pub use settings::{set_settings, settings};

fn unmoved<A, T>(_: A) -> Result<T> {
    Err(Error::Busy)
}

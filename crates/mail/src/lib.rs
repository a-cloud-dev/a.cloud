mod address;
mod letter;
mod queue;
mod relay;
mod server;
mod session;
mod written;

pub use address::parse_address;
pub use letter::{Draft, File, Letter, Person, compose};
pub use queue::{
    Attempt, Due, FORGET, MAX_ATTEMPTS, Order, Owner, Reply, Submitted, cancel, claim,
    fail_overdue, find, forget_app, forget_finished, put, release, settle, submissions,
};
pub use relay::Relay;
pub use server::{Server, clear_server, server, set_server};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("{0}")]
    Limit(&'static str),
    #[error("it has been sent")]
    Sent,
    #[error(transparent)]
    Base(#[from] acloud_base::Error),
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Base(error.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

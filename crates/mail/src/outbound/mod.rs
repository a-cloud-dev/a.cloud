mod config;
pub mod dkim;
pub mod dsn;
mod notice;
pub mod policy;
pub mod relay;
mod route;
mod send;
pub mod sts;
mod worker;

pub use config::{DeliveryConfig, Relay, RelayTls};
pub use send::normalize;
pub use worker::Worker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Delivered,
    Unreachable(String),
    Temporary(String),
    Permanent(String),
}

impl Outcome {
    pub(crate) fn after(self, earlier: Self) -> Self {
        match (&self, &earlier) {
            (Self::Unreachable(_), Self::Temporary(_) | Self::Permanent(_)) => earlier,
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Outcome;

    #[test]
    fn a_closed_address_does_not_hide_what_an_earlier_one_answered() {
        let answered = Outcome::Temporary("no STARTTLS".to_owned());
        let closed = Outcome::Unreachable("refused".to_owned());
        assert_eq!(closed.clone().after(answered.clone()), answered);
        assert_eq!(answered.clone().after(closed.clone()), answered);
    }
}

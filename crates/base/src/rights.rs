mod lease;
mod loads;
mod proof;
mod raise;
mod revision;
mod settle;

use std::time::Duration;

pub use lease::{Lease, Load, Shown};
pub use loads::Loads;
pub use proof::{Kept, Moment, Proof, Standing, WITHDRAWN_WITHIN};
pub use raise::{Raise, commit_rights, noting_rights};
pub use revision::advance;
pub use settle::{Settlement, settle, settle_newest};

pub const CHANNEL_RIGHTS: &str = "acloud_plugin_rights";
const HEARTBEAT: Duration = Duration::from_millis(500);
const LEAVE: Duration = Duration::from_secs(1);
const NODE_ID_BYTES: usize = 16;

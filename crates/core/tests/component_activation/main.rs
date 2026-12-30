mod activation;
mod backup;
mod clock;
mod concurrency;
mod doors;
mod earlier;
mod grants;
mod install;
mod outdated;
mod platform_rights;
mod publisher;
mod raised;
mod raises;
mod resolver;
mod revocation;
mod rights;
#[cfg(test)]
mod rights_bench;
mod rollback;
mod rooms_load;
mod samples;
mod shared_load;
mod standing_state;
mod storage;
mod switched_off;
mod who_did;
mod who_may;

use acloud_core::testing::{counted as statements, releases as support};

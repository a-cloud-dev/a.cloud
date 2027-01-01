mod app_file;
mod app_reading;
mod app_store;
mod backup;
mod create_user;
mod healthcheck;
mod key_check;
mod leaving;
mod open_network;
mod outgoing_messages;
mod plugin_work;
pub(crate) mod running;
mod search_backfill;
mod search_work;
mod serve;
mod sweep;
mod unreachable;

use laravel::console::Commands;

pub use app_reading::app_reading;
pub use app_store::app_store;
pub use leaving::leaving;
pub use outgoing_messages::outgoing_messages;
pub use plugin_work::plugin_work;
pub use running::{stay, take_over};
pub use search_work::search_work;
pub use sweep::sweep;

pub fn register(commands: &mut Commands) {
    commands
        .add::<serve::Serve>()
        .add::<healthcheck::Healthcheck>()
        .add::<search_work::SearchWork>()
        .add::<search_backfill::SearchBackfill>()
        .add::<backup::BackupCreate>()
        .add::<backup::BackupRestore>()
        .add::<create_user::CreateUser>()
        .add::<key_check::KeyCheck>()
        .add::<open_network::OpenNetwork>();
    register_without_a_server(commands);
}

pub fn register_without_a_server(commands: &mut Commands) {
    app_file::register(commands);
}

pub fn needs_no_server(arguments: impl Iterator<Item = String>) -> bool {
    let mut words = arguments.filter(|word| !word.starts_with('-'));
    words
        .next()
        .is_some_and(|command| app_file::is_named(&command))
}

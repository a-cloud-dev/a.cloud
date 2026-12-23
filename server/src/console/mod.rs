mod backup;
mod chat_upkeep;
mod collection_alarms;
mod create_user;
mod healthcheck;
mod mail_healthcheck;
mod mail_outbox;
mod mail_serve;
mod plugin_work;
mod search_backfill;
mod search_work;
mod serve;
mod sweep;
mod unreachable;

use laravel::console::Commands;

pub use chat_upkeep::chat_upkeep;
pub use collection_alarms::collection_alarms;
pub use mail_outbox::mail_outbox;
pub use plugin_work::plugin_work;
pub use search_work::search_work;
pub use sweep::sweep;

pub fn register(commands: &mut Commands) {
    commands
        .add::<serve::Serve>()
        .add::<healthcheck::Healthcheck>()
        .add::<mail_serve::MailServe>()
        .add::<mail_healthcheck::MailHealthcheck>()
        .add::<search_work::SearchWork>()
        .add::<search_backfill::SearchBackfill>()
        .add::<backup::BackupCreate>()
        .add::<backup::BackupRestore>()
        .add::<create_user::CreateUser>();
}

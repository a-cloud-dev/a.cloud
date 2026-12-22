mod backup;
mod calendar_feeds;
mod chat_upkeep;
mod create_user;
mod healthcheck;
mod mail_healthcheck;
mod mail_serve;
mod meetings;
#[cfg(feature = "component-runtime")]
mod plugin_work;
mod reminders;
mod search_backfill;
mod search_work;
mod serve;
mod sweep;

use laravel::console::Commands;

pub use calendar_feeds::{refresh_feeds, remind_events};
pub use chat_upkeep::chat_upkeep;
pub use meetings::expire_requests;
#[cfg(feature = "component-runtime")]
pub use plugin_work::plugin_work;
pub use reminders::remind_due;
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

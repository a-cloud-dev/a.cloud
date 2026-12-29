use acloud_core::Cloud;
use laravel::Application;
use laravel::console::{Console, clap, command};

use crate::services::seals;

#[derive(clap::Parser)]
#[command(
    name = "key:check",
    about = "Check that every stored secret opens with APP_KEY alone"
)]
pub(super) struct KeyCheck;

#[command]
impl KeyCheck {
    async fn handle(self, app: &Application, console: &mut Console) -> laravel::Result<u8> {
        let cloud = laravel::resolve::<Cloud>().await?;
        let closed = seals::not_opened_by_the_key(&cloud, app.config()).await?;
        if closed == 0 {
            console.success("Every stored secret opens with APP_KEY.");
            return Ok(0);
        }
        console.error(format!(
            "{closed} stored secrets do not open with APP_KEY. Add the key they were sealed with to APP_PREVIOUS_KEYS, or enter them anew."
        ));
        Ok(1)
    }
}

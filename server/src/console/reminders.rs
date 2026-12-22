use acloud_core::Cloud;
use laravel::prelude::Inject;

use crate::support::project_work;

pub async fn remind_due(cloud: Inject<Cloud>) -> laravel::Result<()> {
    let reminded = project_work::remind_due(&cloud).await?;
    tracing::info!(reminded, "project due-date reminders sent");
    Ok(())
}

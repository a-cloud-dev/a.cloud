use acloud_core::Cloud;
use laravel::prelude::Inject;
use laravel::queue::{Queueable, job};

use crate::support::project_work;

#[derive(Queueable)]
pub struct RunRules {
    pub issue: i64,
    pub event: String,
}

#[job]
impl RunRules {
    async fn handle(self, cloud: Inject<Cloud>) -> laravel::Result<()> {
        project_work::run_rules(&cloud, self.issue, &self.event).await?;

        Ok(())
    }
}

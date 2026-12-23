use acloud_mail::submission::Submission;
use laravel::prelude::*;

pub async fn mail_outbox(submission: Inject<Submission>) -> laravel::Result<()> {
    if let Err(error) = submission.send_due().await {
        tracing::warn!(%error, "waiting messages could not be sent");
    }
    Ok(())
}

use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgNotification;

use crate::events::NodeListener;
use crate::iam::Iam;
use crate::plugins::CHANNEL_RIGHTS;
use crate::users::Users;

const CHANNEL_AUTH: &str = "acloud_auth";
const RETRY: Duration = Duration::from_secs(1);

pub(crate) struct Kept {
    pub(crate) users: Users,
    pub(crate) iam: Iam,
}

impl Kept {
    fn forget(&self, heard: Option<&PgNotification>) {
        let channel = heard.map(PgNotification::channel);
        if channel != Some(CHANNEL_RIGHTS) {
            self.users.invalidate();
        }
        if channel != Some(CHANNEL_AUTH) {
            self.iam.invalidate();
        }
    }
}

pub(crate) fn listen(db: PgPool, kept: Kept) {
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(run(db, kept));
    }
}

async fn run(db: PgPool, kept: Kept) {
    while !db.is_closed() {
        if let Ok(mut listener) = NodeListener::connect(&db, &[CHANNEL_AUTH, CHANNEL_RIGHTS]).await
        {
            kept.forget(None);
            while let Ok(heard) = listener.try_recv().await {
                kept.forget(heard.as_ref());
            }
        }
        kept.forget(None);
        tokio::time::sleep(RETRY).await;
    }
}

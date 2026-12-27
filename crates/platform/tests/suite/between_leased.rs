use std::time::Duration;

use acloud_apps::{Change, ComponentGrant};
use acloud_base::rights::settle_newest;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::rights::mute_notifications;
use acloud_core::users::UserUpdate;
use acloud_runtime::Limits;
use acloud_store::Limits as StoreLimits;

use crate::between::around_a_change;
use crate::harness::{Env, NOTES, SCOPE};
use crate::switching::turn;
use crate::withdrawal::leased;

const PROMISED: Duration = Duration::from_secs(4);
const LONGER_THAN_THE_PROMISE: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug)]
enum Taken {
    Grant,
    App,
    Account,
}

const EVERY_WAY: [Taken; 3] = [Taken::Grant, Taken::App, Taken::Account];

impl Taken {
    const fn step(self) -> &'static [&'static str] {
        match self {
            Self::Grant => &["get", "label"],
            Self::App => &["log", "still here"],
            Self::Account => &["whoami"],
        }
    }

    async fn take(self, env: &Env) {
        match self {
            Self::Grant => revoke(env).await,
            Self::App => turn(&env.cloud, NOTES, false).await.unwrap(),
            Self::Account => block(env).await,
        }
    }
}

async fn revoke(env: &Env) {
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "acloud:platform/config",
        resource: None,
    };
    committed(&env.cloud, async |tx| {
        acloud_apps::permit(tx, SCOPE, Change::Revoke(grant), &By::System("test")).await
    })
    .await
    .unwrap();
}

async fn block(env: &Env) {
    let update = UserUpdate {
        display_name: "Bob".into(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    let users = &env.cloud.users;
    users
        .update(&By::System("test"), env.bob, &update)
        .await
        .unwrap();
}

async fn patient() -> Env {
    let limits = StoreLimits {
        lock_timeout: LONGER_THAN_THE_PROMISE,
        statement_timeout: LONGER_THAN_THE_PROMISE,
        ..StoreLimits::default()
    };
    let env = Env::with(limits, Limits::default()).await;
    env.migrate(NOTES).await;
    env
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_taken_away_inside_a_request_stops_its_next_call_at_once() {
    for what in EVERY_WAY {
        let env = Env::migrated().await;
        let _rights = leased(&env).await;
        let taken = async {
            what.take(&env).await;
            settle_newest(&env.cloud.db).await.unwrap();
        };

        let (before, after) = around_a_change(&env, env.bob, what.step(), taken).await;

        assert!(before.starts_with("ok:"), "{what:?}: {before}");
        assert_eq!(after, "err:denied:", "{what:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_stops_the_next_call_of_a_request_in_time() {
    for what in EVERY_WAY {
        let env = patient().await;
        mute_notifications(&env.cloud.owner).await.unwrap();
        let _rights = leased(&env).await;
        let taken = async {
            what.take(&env).await;
            tokio::time::sleep(PROMISED).await;
        };

        let (before, after) = around_a_change(&env, env.bob, what.step(), taken).await;

        assert!(before.starts_with("ok:"), "{what:?}: {before}");
        assert_eq!(after, "err:denied:", "{what:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_database_the_next_call_of_a_request_is_refused() {
    for what in EVERY_WAY {
        let env = patient().await;
        let _rights = leased(&env).await;
        let lost = async {
            env.cloud.db.close().await;
            tokio::time::sleep(PROMISED).await;
        };

        let (before, after) = around_a_change(&env, env.bob, what.step(), lost).await;

        assert!(before.starts_with("ok:"), "{what:?}: {before}");
        assert_eq!(after, "err:unavailable:", "{what:?}");
    }
}

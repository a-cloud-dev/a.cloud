use std::time::{Duration, Instant};

use acloud_apps::{Change, ComponentGrant};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::rights::mute_notifications;
use acloud_core::users::{NewUser, UserUpdate};
use acloud_rights::{Call, Error, Principal, Rights};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tempfile::TempDir;

use crate::rights::leased;
use crate::support::{SCOPE, TestResult, World, spec, world};

const SQL: &str = "acloud:platform/sql";
pub const SQL_VERSION: &str = "acloud:platform/sql@1.0.0";
const LOG: &str = "acloud:platform/log@1.0.0";
pub const HOST: &str = "api.example.test";
const PROMISED: Duration = Duration::from_secs(4);
const LOOK: Duration = Duration::from_millis(50);

pub struct Stage {
    pub world: World,
    pub digest: String,
    pub user: i64,
}

struct Second {
    rights: Rights,
    db: PgPool,
    _cloud: Cloud,
    _data: TempDir,
}

#[derive(Clone, Copy, Debug)]
pub enum Taken {
    Grant,
    Host,
    App,
    Account,
}

pub const EVERY_WAY: [Taken; 4] = [Taken::Grant, Taken::Host, Taken::App, Taken::Account];

const fn grant(
    capability: &'static str,
    resource: Option<&'static str>,
) -> ComponentGrant<'static> {
    ComponentGrant {
        plugin: "app",
        capability,
        resource,
    }
}

pub async fn account(world: &World, name: &str, is_admin: bool) -> TestResult<i64> {
    let account = NewUser {
        username: name.to_owned(),
        display_name: name.to_owned(),
        email: None,
        password: "correct horse battery staple".to_owned(),
        is_admin,
        quota_bytes: None,
    };
    let created = world
        .cloud
        .users
        .create(&By::System("test"), account)
        .await?;
    Ok(created.id)
}

pub async fn staged(db: PgPool) -> TestResult<Stage> {
    let world = world(db)?;
    let manifest = json!({"capabilities": {"scopes": [SQL], "http": [HOST]}});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    account(&world, "root", true).await?;
    let user = account(&world, "ada", false).await?;
    let stage = Stage {
        world,
        digest: app.digest,
        user,
    };
    stage.give_back().await?;
    Ok(stage)
}

impl Stage {
    pub async fn call(&self) -> TestResult<Call> {
        let active = self.world.active_generation(SCOPE).await?;
        Ok(Call {
            scope: SCOPE.to_owned(),
            generation: active.ok_or("no generation is active")?,
            tenant: "main".to_owned(),
            plugin: "app".to_owned(),
            digest: self.digest.clone(),
            principal: Principal::User(self.user),
            agent_key: None,
            is_unattended: false,
        })
    }

    async fn change(&self, change: Change<'_>) -> TestResult {
        let by = By::System("test");
        committed(&self.world.cloud, async |tx| {
            acloud_apps::permit(tx, SCOPE, change, &by).await
        })
        .await?;
        Ok(())
    }

    async fn block(&self, is_disabled: bool) -> TestResult {
        let account = UserUpdate {
            display_name: "Ada".into(),
            email: None,
            is_admin: false,
            is_disabled,
            quota_bytes: None,
        };
        let users = &self.world.cloud.users;
        users
            .update(&By::System("test"), self.user, &account)
            .await?;
        Ok(())
    }

    pub async fn take(&self, what: Taken) -> TestResult {
        match what {
            Taken::Grant => self.change(Change::Revoke(grant(SQL, None))).await,
            Taken::Host => self.change(Change::Revoke(grant("http", Some(HOST)))).await,
            Taken::App => Ok(self.world.turn("app", false).await?),
            Taken::Account => self.block(true).await,
        }
    }

    async fn give_back(&self) -> TestResult {
        self.world.turn("app", true).await?;
        self.block(false).await?;
        for wanted in [grant(SQL, None), grant("http", Some(HOST))] {
            self.change(Change::Grant(wanted, &self.digest)).await?;
        }
        Ok(())
    }

    async fn second(&self, most: u32) -> TestResult<Second> {
        let db = PgPoolOptions::new()
            .max_connections(most)
            .acquire_timeout(Duration::from_secs(1))
            .connect_with((*self.world.db.connect_options()).clone())
            .await?;
        let data = tempfile::tempdir()?;
        let cloud = Cloud::with_pool(db.clone(), data.path())?;
        let rights = cloud.rights();
        leased(&rights).await?;
        Ok(Second {
            rights,
            db,
            _cloud: cloud,
            _data: data,
        })
    }
}

pub async fn ask(rights: &Rights, call: &Call, what: Taken) -> Result<(), Error> {
    match what {
        Taken::Grant => rights.require(call, SQL_VERSION).await,
        Taken::Host => rights.require_host(call, HOST).await,
        Taken::App => rights.require(call, LOG).await,
        Taken::Account => rights.person(call).await.map(drop),
    }
}

#[sqlx::test]
async fn a_right_taken_away_is_refused_as_soon_as_the_change_returned(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let second = stage.second(5).await?;
    for what in EVERY_WAY {
        let call = stage.call().await?;
        ask(&second.rights, &call, what).await?;

        stage.take(what).await?;
        acloud_base::rights::settle_newest(&stage.world.db).await?;

        let answer = ask(&second.rights, &call, what).await;
        assert!(matches!(answer, Err(Error::Denied)), "{what:?}: {answer:?}");
        stage.give_back().await?;
        acloud_base::rights::settle_newest(&stage.world.db).await?;
    }
    assert_eq!(second.rights.database_checks(), 0);
    Ok(())
}

#[sqlx::test]
async fn a_server_that_hears_nothing_refuses_a_right_taken_away_in_time(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    mute_notifications(&db).await?;
    for what in EVERY_WAY {
        let second = stage.second(5).await?;
        let call = stage.call().await?;
        ask(&second.rights, &call, what).await?;

        stage.take(what).await?;

        let started = Instant::now();
        while ask(&second.rights, &call, what).await.is_ok() {
            assert!(started.elapsed() < PROMISED, "{what:?}");
            tokio::time::sleep(LOOK).await;
        }
        let answer = ask(&second.rights, &call, what).await;
        assert!(matches!(answer, Err(Error::Denied)), "{what:?}: {answer:?}");
        stage.give_back().await?;
    }
    Ok(())
}

#[sqlx::test]
async fn without_a_database_no_right_is_answered_from_what_was_last_known(
    db: PgPool,
) -> TestResult {
    let stage = staged(db).await?;
    let second = stage.second(5).await?;
    let call = stage.call().await?;
    for what in EVERY_WAY {
        ask(&second.rights, &call, what).await?;
    }

    second.db.close().await;
    tokio::time::sleep(PROMISED).await;

    for what in EVERY_WAY {
        let answer = ask(&second.rights, &call, what).await;
        assert!(
            matches!(answer, Err(Error::Unavailable)),
            "{what:?}: {answer:?}"
        );
    }
    Ok(())
}

#[sqlx::test]
async fn when_the_proof_ran_out_the_database_is_asked(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let second = stage.second(5).await?;
    let mut stalled = db.begin().await?;
    sqlx::query("LOCK TABLE plugin_rights_nodes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *stalled)
        .await?;
    tokio::time::sleep(PROMISED).await;
    assert_eq!(second.rights.leased_revision(), None);

    for what in EVERY_WAY {
        let call = stage.call().await?;
        ask(&second.rights, &call, what).await?;
        stage.take(what).await?;
        let answer = ask(&second.rights, &call, what).await;
        assert!(matches!(answer, Err(Error::Denied)), "{what:?}: {answer:?}");
        stage.give_back().await?;
    }

    stalled.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn a_blocked_person_has_no_platform_right_either(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let second = stage.second(5).await?;
    let call = stage.call().await?;
    second.rights.require(&call, SQL_VERSION).await?;

    stage.take(Taken::Account).await?;
    acloud_base::rights::settle_newest(&stage.world.db).await?;

    for interface in [SQL_VERSION, LOG] {
        let answer = second.rights.require(&call, interface).await;
        assert!(matches!(answer, Err(Error::Denied)), "{interface}");
    }
    let host = second.rights.require_host(&call, HOST).await;
    assert!(matches!(host, Err(Error::Denied)));
    Ok(())
}

#[sqlx::test]
async fn only_what_was_declared_and_granted_to_this_release_is_a_right(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    sqlx::query(
        "INSERT INTO plugin_component_grants
         SELECT (jsonb_populate_record(g, jsonb_build_object('capability', c.name))).*
         FROM plugin_component_grants g, (VALUES ('acloud:platform/blobs')) c (name)
         WHERE g.capability = $1",
    )
    .bind(SQL)
    .execute(&db)
    .await?;
    let second = stage.second(5).await?;
    let call = stage.call().await?;
    let other = Call {
        digest: "0".repeat(64),
        ..call.clone()
    };

    let undeclared = second.rights.require(&call, "acloud:platform/blobs@1.0.0");
    let not_granted = second.rights.require(&call, "acloud:platform/jobs@1.0.0");
    let another_host = second.rights.require_host(&call, "other.example.test");
    let another_release = second.rights.require(&other, SQL_VERSION);

    assert!(matches!(undeclared.await, Err(Error::Denied)));
    assert!(matches!(not_granted.await, Err(Error::Denied)));
    assert!(matches!(another_host.await, Err(Error::Denied)));
    assert!(matches!(another_release.await, Err(Error::Denied)));
    Ok(())
}

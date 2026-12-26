use acloud_core::iam::By;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_core::plugins::Rights;
use acloud_core::testing::rights::mute_notifications;
use acloud_core::users::UserUpdate;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, copy, sink};
use tokio::net::TcpListener;

use crate::rights::{Stage, leased, staged};
use crate::support::TestResult;

const PROMISED: Duration = Duration::from_secs(4);
const LOOK: Duration = Duration::from_millis(50);
const PASSWORD: &str = "correct horse battery staple";
const CLIENT: &str = "203.0.113.7";
const REFUSED: &str = "198.51.100.0/24";
const INSIDE: IpAddr = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7));

#[derive(Clone, Copy, Debug)]
enum Bus {
    Postgres,
    Nats,
}

struct Second {
    cloud: Cloud,
    db: PgPool,
    _rights: Rights,
    _data: TempDir,
}

async fn silent_nats() -> TestResult<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move { copy(&mut stream.take(u64::MAX), &mut sink()).await });
        }
    });
    Ok(format!("nats://{address}"))
}

async fn second(db: &PgPool, bus: Bus) -> TestResult<Second> {
    let url = match bus {
        Bus::Postgres => None,
        Bus::Nats => Some(silent_nats().await?),
    };
    let own = PgPoolOptions::new()
        .connect_with((*db.connect_options()).clone())
        .await?;
    let data = tempfile::tempdir()?;
    let cloud = Cloud::with_options(own.clone(), data.path(), None, url.as_deref())?;
    let rights = cloud.plugins.rights();
    leased(&rights).await?;
    Ok(Second {
        cloud,
        db: own,
        _rights: rights,
        _data: data,
    })
}

async fn within_the_promise<F: Future<Output = bool>>(what: &str, bus: Bus, is_so: impl Fn() -> F) {
    let started = Instant::now();
    while !is_so().await {
        let waited = started.elapsed();
        assert!(waited < PROMISED, "{what} with {bus:?} after {waited:?}");
        tokio::time::sleep(LOOK).await;
    }
}

async fn is_refused(cloud: &Cloud) -> Result<bool> {
    let zones = cloud.access.snapshot().await?;
    Ok(zones.is_refused(INSIDE))
}

async fn a_refused_network(db: &PgPool, stage: &Stage, bus: Bus) -> TestResult {
    let access = &stage.world.cloud.access;
    access.save_refused(&By::System("test"), &[]).await?;
    let second = second(db, bus).await?;
    assert!(!is_refused(&second.cloud).await?);

    access
        .save_refused(&By::System("test"), &[REFUSED.to_owned()])
        .await?;

    within_the_promise("a refused network", bus, || async {
        is_refused(&second.cloud).await.unwrap_or(false)
    })
    .await;
    second.db.close().await;
    within_the_promise("networks without a database", bus, || async {
        is_refused(&second.cloud).await.is_err()
    })
    .await;
    Ok(())
}

#[sqlx::test]
async fn a_server_that_hears_nothing_knows_a_refused_network_in_time(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    mute_notifications(&db).await?;
    for bus in [Bus::Postgres, Bus::Nats] {
        a_refused_network(&db, &stage, bus).await?;
    }
    Ok(())
}

async fn signs_in(cloud: &Cloud, secret: &str) -> Result<bool> {
    match cloud.tokens.authenticate("ada", secret, CLIENT).await {
        Ok(_) => Ok(true),
        Err(Error::Unauthorized) => Ok(false),
        Err(error) => Err(error),
    }
}

async fn a_removed_app_password(second: &Cloud, stage: &Stage, bus: Bus) -> TestResult {
    let tokens = &stage.world.cloud.tokens;
    let (token, secret) = tokens.issue(stage.user, "phone").await?;
    assert!(signs_in(second, &secret).await?);
    tokens.revoke(stage.user, token.id).await?;
    refused_in_time("a removed app password", bus, (second, &secret)).await;
    Ok(())
}

async fn a_changed_account(second: &Cloud, stage: &Stage, bus: Bus) -> TestResult {
    let users = &stage.world.cloud.users;
    assert!(signs_in(second, PASSWORD).await?);
    let next = "another horse battery staple";
    users
        .change_password(
            stage.user,
            next.to_owned(),
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        )
        .await?;
    refused_in_time("a changed password", bus, (second, PASSWORD)).await;

    assert!(signs_in(second, next).await?);
    users
        .update(
            &acloud_core::iam::By::System("test"),
            stage.user,
            &account(true),
        )
        .await?;
    refused_in_time("a blocked account", bus, (second, next)).await;

    users
        .update(
            &acloud_core::iam::By::System("test"),
            stage.user,
            &account(false),
        )
        .await?;
    users
        .change_password(
            stage.user,
            PASSWORD.to_owned(),
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        )
        .await?;
    Ok(())
}

async fn refused_in_time(what: &str, bus: Bus, (cloud, secret): (&Cloud, &str)) {
    within_the_promise(what, bus, || async {
        matches!(signs_in(cloud, secret).await, Ok(false))
    })
    .await;
}

async fn a_sign_in_without_a_database(second: &Second, bus: Bus) -> TestResult {
    assert!(signs_in(&second.cloud, PASSWORD).await?);
    second.db.close().await;
    within_the_promise("a sign-in without a database", bus, || async {
        signs_in(&second.cloud, PASSWORD).await.is_err()
    })
    .await;
    Ok(())
}

fn account(is_disabled: bool) -> UserUpdate {
    UserUpdate {
        display_name: "Ada".into(),
        email: None,
        is_admin: false,
        is_disabled,
        quota_bytes: None,
    }
}

#[sqlx::test]
async fn a_server_that_hears_nothing_ends_kept_sign_ins_in_time(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let admin = acloud_core::users::NewUser {
        username: "root".into(),
        display_name: "Root".into(),
        email: None,
        password: PASSWORD.into(),
        is_admin: true,
        quota_bytes: None,
    };
    stage
        .world
        .cloud
        .users
        .create(&acloud_core::iam::By::System("test"), admin)
        .await?;
    mute_notifications(&db).await?;
    for bus in [Bus::Postgres, Bus::Nats] {
        let second = second(&db, bus).await?;
        a_removed_app_password(&second.cloud, &stage, bus).await?;
        a_changed_account(&second.cloud, &stage, bus).await?;
        a_sign_in_without_a_database(&second, bus).await?;
    }
    Ok(())
}

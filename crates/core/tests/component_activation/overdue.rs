use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use acloud_base::Error;
use acloud_base::secret::unix_now;
use acloud_core::iam::By;
use acloud_core::outgoing::{NewMessage, put};
use acloud_core::testing::committed;
use acloud_core::users::NewUser;
use sqlx::PgPool;

use crate::support::{TestResult, World, spec, world};

const HOUR: i64 = 3600;
const ROUNDS: usize = 10;

async fn queue(world: &World, user: i64, key: &str, send_at: i64) -> TestResult<i64> {
    let message = NewMessage {
        user,
        app: "app",
        key,
        subject: "Lunch",
        recipients: vec!["bob@example.test".to_owned()],
        content: b"Subject: Lunch".to_vec(),
        send_at,
    };
    put(&mut *world.cloud.connection().await?, message).await?;
    Ok(
        sqlx::query_scalar("SELECT id FROM outgoing_messages WHERE key = $1")
            .bind(key)
            .fetch_one(&world.db)
            .await?,
    )
}

async fn state(world: &World, id: i64) -> TestResult<(String, String, bool)> {
    Ok(sqlx::query_as(
        "SELECT state, error, content IS NOT NULL FROM outgoing_messages WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&world.db)
    .await?)
}

async fn person(world: &World) -> TestResult<i64> {
    let new = NewUser {
        username: "ann".to_owned(),
        display_name: "Ann".to_owned(),
        email: None,
        password: "a long enough password".to_owned(),
        is_admin: false,
        quota_bytes: None,
    };
    Ok(world.cloud.users.create(&By::System("test"), new).await?.id)
}

async fn removed(world: &World) -> TestResult {
    world.turn("app", false).await?;
    Ok(world.uninstall("app").await?)
}

#[sqlx::test]
async fn what_came_due_while_an_app_was_removed_is_never_sent(db: PgPool) -> TestResult {
    let world = world(db)?;
    let ann = person(&world).await?;
    for round in 0..ROUNDS {
        world.stage(spec("app")).await?;
        let due = queue(&world, ann, &format!("due {round}"), unix_now() - 1).await?;
        let later = queue(&world, ann, &format!("later {round}"), unix_now() + HOUR).await?;
        removed(&world).await?;
        assert_eq!(state(&world, due).await?.0, "waiting");

        let is_over = Arc::new(AtomicBool::new(false));
        let (outgoing, stop) = (world.cloud.outgoing.clone(), is_over.clone());
        let sending = tokio::spawn(async move {
            let mut claimed = Vec::new();
            while !stop.load(Ordering::Relaxed) {
                claimed.extend(outgoing.claim().await?.map(|due| due.id));
                tokio::task::yield_now().await;
            }
            claimed.extend(outgoing.claim().await?.map(|due| due.id));
            acloud_base::Result::Ok(claimed)
        });
        world.stage(spec("app")).await?;
        tokio::time::sleep(Duration::from_millis(20)).await;
        is_over.store(true, Ordering::Relaxed);

        assert_eq!(sending.await??, Vec::<i64>::new(), "round {round}");
        let failed = "the app was removed when this was due".to_owned();
        assert_eq!(
            state(&world, due).await?,
            ("failed".to_owned(), failed, false)
        );
        assert_eq!(
            state(&world, later).await?,
            ("waiting".to_owned(), String::new(), true)
        );
        removed(&world).await?;
    }
    Ok(())
}

#[sqlx::test]
async fn only_what_a_removed_app_left_is_forgotten(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.stage(spec("app")).await?;
    let forget = async || {
        committed(&world.cloud, async |tx| {
            acloud_apps::forget(tx, "app", &By::System("test")).await
        })
        .await
    };

    assert!(matches!(forget().await, Err(Error::NotFound)));
    removed(&world).await?;
    forget().await?;
    let left = acloud_apps::left_behind(&mut *world.cloud.connection().await?).await?;
    assert!(left.is_empty());
    Ok(())
}

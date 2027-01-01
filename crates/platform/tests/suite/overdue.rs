use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use acloud_apps::{ComponentArtifact, ComponentInstall, ComponentStaging, Cutover};
use acloud_base::secret::unix_now;
use acloud_core::iam::By;
use acloud_core::users::NewUser;
use acloud_mail::{Letter, Order, Owner, claim, fail_overdue, put};
use sqlx::PgPool;

use acloud_core::testing::releases::{SCOPE, TestResult, World, authority_of, spec, world};

const HOUR: i64 = 3600;
const ROUNDS: usize = 10;

async fn queue(world: &World, user: i64, key: &str, send_at: i64) -> TestResult<i64> {
    let letter = Letter {
        subject: "Lunch".to_owned(),
        recipients: vec!["bob@example.test".to_owned()],
        content: b"Subject: Lunch".to_vec(),
    };
    let order = Order {
        key,
        send_at: Some(send_at),
        undo_seconds: 0,
    };
    let c = &mut *world.cloud.connection().await?;
    Ok(put(c, Owner { user, app: "app" }, letter, order).await?)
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

async fn returns(world: &World, is_installed: bool) -> TestResult {
    let spec = spec("app");
    let digest = blake3::hash(b"app@1.0.0").to_hex().to_string();
    let install = ComponentInstall {
        page: None,
        scope: SCOPE,
        staging: ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: "app",
                version: "1.0.0",
                digest: &digest,
                blob_hash: &digest,
                authority: &authority_of("app"),
            },
            manifest: &spec.manifest,
            imports: &[],
            exports: &[],
            migrations: &[],
            files: &[],
            registry_id: None,
            author: None,
        },
        capabilities: &[],
        connections: &[],
        subscriptions: None,
        artwork: None,
        expected_revision: acloud_apps::standing(&mut *world.cloud.connection().await?, SCOPE)
            .await?
            .revision,
        cutover: Cutover::Drain,
        turn_on: true,
    };
    let by = By::System("test");
    let planned = acloud_apps::plan(&world.cloud.base, &install, &by).await?;
    let mut tx = world.cloud.base.begin();
    let returned = if is_installed {
        acloud_apps::install(&mut tx, &install, &planned, &by)
            .await?
            .1
    } else {
        acloud_apps::stage(&mut tx, &install.staging, &by).await?
    };
    let app = returned.app().ok_or("the app is not known as returned")?;
    fail_overdue(tx.conn().await?, app).await?;
    Ok(tx.commit().await?)
}

#[sqlx::test(migrations = "../core/migrations")]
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
        let (base, stop) = (world.cloud.base.clone(), is_over.clone());
        let sending = tokio::spawn(async move {
            let mut claimed = Vec::new();
            while !stop.load(Ordering::Relaxed) {
                claimed.extend(
                    claim(&mut *base.connection().await?, "worker-test")
                        .await?
                        .map(|due| due.id),
                );
                tokio::task::yield_now().await;
            }
            claimed.extend(
                claim(&mut *base.connection().await?, "worker-test")
                    .await?
                    .map(|due| due.id),
            );
            acloud_base::Result::Ok(claimed)
        });
        returns(&world, round % 2 == 0).await?;
        world.turn("app", true).await?;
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

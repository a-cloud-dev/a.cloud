use acloud_core::iam::By;
use std::time::{Duration, Instant};

use acloud_base::Result;
use acloud_base::rights::{Raise, Settlement, noting_rights};
use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_core::security_overview::revoke_tokens_of;
use acloud_core::users::{NewUser, UserUpdate};
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::rights::{Stage, staged};
use crate::support::TestResult;

const PROMISED: Duration = Duration::from_secs(4);
const USUAL_WAIT: Duration = Duration::from_secs(10);

async fn revision(db: &PgPool) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT revision FROM plugin_rights_revision")
            .fetch_one(db)
            .await?,
    )
}

async fn noted<T>(
    stage: &Stage,
    what: &str,
    change: impl Future<Output = Result<T>>,
) -> TestResult<T> {
    let before = revision(&stage.world.db).await?;
    let (outcome, raise) = noting_rights(change).await;
    let after = revision(&stage.world.db).await?;
    assert!(after > before, "{what} raises nothing");
    assert!(raise.is_some(), "{what} is not noted");
    Ok(outcome?)
}

fn rule(name: &str) -> RuleFields {
    RuleFields {
        name: name.to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.share.link".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

fn account(name: &str, is_disabled: bool) -> UserUpdate {
    UserUpdate {
        display_name: name.to_owned(),
        email: None,
        is_admin: false,
        is_disabled,
        quota_bytes: None,
    }
}

async fn admin(cloud: &Cloud) -> Result<i64> {
    let root = NewUser {
        username: "root".into(),
        display_name: "Root".into(),
        email: None,
        password: "correct horse battery staple".into(),
        is_admin: true,
        quota_bytes: None,
    };
    Ok(cloud
        .users
        .create(&acloud_core::iam::By::System("test"), root)
        .await?
        .id)
}

#[sqlx::test]
async fn every_change_of_rights_is_noted_for_its_request(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let cloud = &stage.world.cloud;
    let (iam, users, tokens) = (&cloud.iam, &cloud.users, &cloud.tokens);
    let (root, ada) = (admin(cloud).await?, stage.user);

    let by = cloud.by(root);

    let made = noted(&stage, "a new rule", iam.create_rule(&by, &rule("one"))).await?;
    let other = rule("two");
    let changed = iam.update_rule(&by, made.id, &other);
    noted(&stage, "a changed rule", changed).await?;
    noted(&stage, "a removed rule", iam.delete_rule(&by, made.id)).await?;
    let (token, _) = tokens.issue(ada, "phone").await?;
    noted(
        &stage,
        "a password for an app",
        tokens.revoke(ada, token.id),
    )
    .await?;
    let (_, secret) = tokens.issue(ada, "phone").await?;
    noted(&stage, "its secret", tokens.revoke_secret(ada, &secret)).await?;
    tokens.issue(ada, "phone").await?;
    noted(
        &stage,
        "all of them",
        revoke_tokens_of(&db, &acloud_core::iam::By::System("test"), ada),
    )
    .await?;
    tokens.issue(ada, "phone").await?;
    let sessions = &cloud.identity.sessions;
    noted(&stage, "one's own", sessions.end_all_apps(ada)).await?;
    let zones = cloud.access.snapshot().await?.zones.clone();
    let access = &cloud.access;
    noted(
        &stage,
        "the networks",
        access.save_zones(&By::System("test"), &zones),
    )
    .await?;
    let refused = ["198.51.100.0/24".to_owned()];
    noted(
        &stage,
        "a refused network",
        access.save_refused(&By::System("test"), &refused),
    )
    .await?;
    let next = "another horse battery staple".to_owned();
    noted(
        &stage,
        "a new password",
        users.change_password(
            ada,
            next,
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        ),
    )
    .await?;
    noted(
        &stage,
        "a block",
        users.update(
            &acloud_core::iam::By::System("test"),
            ada,
            &account("Ada", true),
        ),
    )
    .await?;
    noted(
        &stage,
        "a removed account",
        users.delete(&acloud_core::iam::By::System("test"), ada),
    )
    .await?;
    Ok(())
}

#[sqlx::test]
async fn a_change_that_touches_no_right_is_not_noted(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let users = &stage.world.cloud.users;
    admin(&stage.world.cloud).await?;

    let (renamed, raise) = noting_rights(users.update(
        &acloud_core::iam::By::System("test"),
        stage.user,
        &account("Ada Byron", false),
    ))
    .await;

    renamed?;
    assert!(raise.is_none());
    Ok(())
}

#[sqlx::test]
async fn without_a_free_connection_the_answer_comes_within_the_promised_time(
    db: PgPool,
) -> TestResult {
    let stage = staged(db.clone()).await?;
    let narrow = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(USUAL_WAIT)
        .connect_with((*db.connect_options()).clone())
        .await?;
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(narrow.clone(), dir.path())?;
    admin(&cloud).await?;
    let blocked = account("Ada", true);
    let (stored, raise) = noting_rights(cloud.users.update(
        &acloud_core::iam::By::System("test"),
        stage.user,
        &blocked,
    ))
    .await;
    stored?;
    let raise: Raise = raise.expect("a raise");
    let _taken = narrow.acquire().await?;
    let started = Instant::now();

    let settled = acloud_base::rights::settle(&cloud.db, raise).await;

    let waited = started.elapsed();
    assert_eq!(settled, Settlement::RanOut);
    assert!(waited < PROMISED + Duration::from_millis(500), "{waited:?}");
    assert!(waited > PROMISED - Duration::from_millis(500), "{waited:?}");
    Ok(())
}

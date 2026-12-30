use acloud_apps::{Change, ComponentGrant};
use acloud_core::backup::AppKey;
use acloud_core::iam::{self, By, Condition, Effect, RuleFields};
use acloud_core::testing::committed;
use acloud_core::testing::plugin_store as store;
use acloud_core::testing::plugin_work::break_read_feed;
use acloud_files::Permissions;
use acloud_platform::testing::outside::without_painter;
use acloud_platform::{Asking, Claim, Host, NewJob, Work};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};
use sqlx::{Connection, PgConnection};

use crate::drive::{background, file, folder, root, share};
use crate::harness::{Env, KINDS, NOTES, SCOPE, TestVault, open_cloud};
use crate::reading_feed::{allow, changed, compare, since};
use crate::watch::{heard, heard_at, now};

const KEY: AppKey<'static> = AppKey {
    value: "a test key that only this test knows",
    from_environment: true,
};

fn person(env: &Env, person: i64) -> Invocation {
    Invocation {
        principal: Principal::User(person),
        ..background(env)
    }
}

fn port(env: &Env) -> Invocation {
    Invocation {
        is_unattended: false,
        ..background(env)
    }
}

fn denial(person: i64) -> RuleFields {
    RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(iam::Principal::User(person)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

async fn revoke(env: &Env, kind: &str) {
    let permitted = ComponentGrant {
        plugin: NOTES,
        capability: "read-all",
        resource: Some(kind),
    };
    committed(&env.cloud, async |tx| {
        let taken = Change::Revoke(permitted);
        acloud_apps::permit(tx, SCOPE, taken, &By::System("test")).await
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_app_could_never_read_is_never_named() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, home, "shared").await;
    file(&env, env.ada, shared, "secret.pdf", "1").await;
    share(&env, shared, Permissions::READ).await;
    let by_admin = env.cloud.by(env.ada);
    let rule = env.cloud.iam.create_rule(&by_admin, &denial(env.bob)).await;
    rule.unwrap();
    allow(&env, env.bob, true).await;

    assert!(heard(&env).await.is_empty());
    let start = since(&env, env.bob, None).await;
    assert_eq!((changed(&start), start.gone.clone()), (vec![], vec![]));
    file(&env, env.ada, shared, "secret.pdf", "2").await;
    assert!(heard_at(&env, now() + 61_000_000).await.is_empty());
    let after = since(&env, env.bob, Some(&start.cursor)).await;

    assert_eq!((changed(&after), after.gone), (vec![], vec![]));
    assert_eq!(after.cursor, start.cursor);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cursor_tells_nothing_about_other_people() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    allow(&env, env.bob, false).await;
    let start = since(&env, env.ada, None).await;
    let of_bob = root(&env, env.bob).await;
    for name in ["a.pdf", "b.pdf", "c.pdf"] {
        file(&env, env.bob, of_bob, name, "1").await;
    }
    since(&env, env.bob, None).await;

    let after = since(&env, env.ada, Some(&start.cursor)).await;

    assert_eq!(after.cursor, start.cursor);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_feed_answers_at_once_and_one_connection_is_enough() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let mut held = Vec::new();
    for _ in 0..4 {
        held.push(env.cloud.db.acquire().await.unwrap());
    }

    env.capabilities
        .gifts
        .watch_reading(SCOPE, now() + 90_000_000_000)
        .await;
    let compared: (i64, Option<i64>, i32) = sqlx::query_as(
        "SELECT counter, sweep_after, failures FROM plugin_kind_grants WHERE person_id = $1",
    )
    .bind(env.ada)
    .fetch_one(&mut *held[0])
    .await
    .unwrap();
    assert_eq!(compared, (1, None, 0));
    let listed = since(&env, env.ada, None).await;
    assert_eq!(changed(&listed), [node]);
    drop(held);

    let mut other = env.cloud.db.begin().await.unwrap();
    let name = format!("kind-feed:main:{NOTES}:{}", env.ada);
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(name)
        .execute(&mut *other)
        .await
        .unwrap();
    let busy = since(&env, env.ada, Some(&listed.cursor)).await;
    assert!(busy.more && busy.changed.is_empty());
    assert_eq!(busy.cursor, listed.cursor);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_given_again_does_not_revive_a_consent() {
    let env = Env::new().await;
    allow(&env, env.ada, false).await;
    revoke(&env, "image/*").await;
    let gifts = &env.capabilities.gifts;
    let digest: String =
        sqlx::query_scalar("SELECT digest FROM plugin_component_live_members WHERE plugin_id = $1")
            .bind(NOTES)
            .fetch_one(&env.cloud.db)
            .await
            .unwrap();
    let give = async |kind: &str| {
        let permitted = ComponentGrant {
            plugin: NOTES,
            capability: "read-all",
            resource: Some(kind),
        };
        committed(&env.cloud, async |tx| {
            let given = Change::Grant(permitted, &digest);
            acloud_apps::permit(tx, SCOPE, given, &By::System("test")).await
        })
        .await
        .unwrap();
    };
    give("image/*").await;
    let narrowed = gifts.reading_of(crate::drive::by(env.ada)).await.unwrap();
    assert_eq!(narrowed.kinds, ["application/pdf"]);

    for kind in KINDS {
        revoke(&env, kind).await;
    }
    for kind in KINDS {
        give(kind).await;
    }
    let found = gifts.reading_of(crate::drive::by(env.ada)).await.unwrap();
    assert!(found.kinds.is_empty());
    let ada = person(&env, env.ada);
    let listed = env.capabilities.drive.mine(
        &ada,
        None,
        Asking {
            kind: "application/pdf",
            after: None,
            limit: 10,
            is_newest_first: false,
        },
    );
    assert!(matches!(listed.await, Err(CapabilityError::Denied)));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_unattended_work_names_a_person() {
    let env = Env::new().await;
    allow(&env, env.ada, false).await;
    let ada = env.ada.to_string();
    let drive = &env.capabilities.drive;

    let guest = drive.reading(&port(&env), Some(&ada)).await;
    assert!(matches!(guest, Err(CapabilityError::Denied)));
    assert!(drive.reading(&background(&env), Some(&ada)).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn work_queued_for_an_agent_stays_the_agents() {
    let env = Env::new().await;
    let by_agent = Invocation {
        agent_key: Some(7),
        ..person(&env, env.ada)
    };
    let queue = &env.capabilities.work;
    let wanted = NewJob {
        name: "digest".into(),
        input: "{}".into(),
        run_at: None,
        key: None,
    };
    let effect = queue.job(&by_agent, wanted).await.unwrap();
    queue.apply(&by_agent, &[effect]).await.unwrap();

    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        now: now() + 1_000_000,
        running: &running,
        per_plugin: 10,
        limit: 10,
    };
    let claimed = queue.claim(SCOPE, claim).await.unwrap();
    let jobs: Vec<_> = claimed
        .iter()
        .filter(|one| matches!(one.work, Work::Job { .. }))
        .map(|one| one.agent_key)
        .collect();

    assert_eq!(jobs, [Some(7)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_feed_that_fails_holds_nobody_up() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    file(&env, env.ada, home, "one.pdf", "1").await;
    let of_bob = root(&env, env.bob).await;
    let node = file(&env, env.bob, of_bob, "two.pdf", "2").await;
    allow(&env, env.ada, false).await;
    allow(&env, env.bob, false).await;
    let mut owner = PgConnection::connect(&env.database).await.unwrap();
    break_read_feed(&mut owner, env.ada).await.unwrap();
    sqlx::query("UPDATE plugin_kind_grants SET compare_at = 0")
        .execute(&env.cloud.db)
        .await
        .unwrap();

    compare(&env).await;

    let listed = since(&env, env.bob, None).await;
    assert_eq!(changed(&listed), [node]);
    let backed_off: (i32, bool) = sqlx::query_as(
        "SELECT failures, retry_at > 0 FROM plugin_kind_grants WHERE person_id = $1",
    )
    .bind(env.ada)
    .fetch_one(&env.cloud.db)
    .await
    .unwrap();
    assert_eq!(backed_off, (1, true));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_kept_by_a_second_share_goes_with_that_share() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let outer = folder(&env, env.ada, home, "outer").await;
    let inner = folder(&env, env.ada, outer, "inner").await;
    let node = file(&env, env.ada, inner, "one.pdf", "1").await;
    let of_outer = share(&env, outer, Permissions::READ).await;
    allow(&env, env.bob, true).await;
    let start = since(&env, env.bob, None).await;
    let of_inner = share(&env, inner, Permissions::READ).await;
    since(&env, env.bob, Some(&start.cursor)).await;

    env.cloud.shares().delete(env.ada, of_outer).await.unwrap();
    let kept = since(&env, env.bob, Some(&start.cursor)).await;
    assert!(kept.gone.is_empty());
    env.cloud.shares().delete(env.ada, of_inner).await.unwrap();
    let after = since(&env, env.bob, Some(&kept.cursor)).await;

    assert_eq!(after.gone, [node]);
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restore_the_app_starts_anew_and_is_told_again() {
    let env = Env::migrated().await;
    let home = root(&env, env.ada).await;
    let kept = file(&env, env.ada, home, "kept.pdf", "1").await;
    let lost = file(&env, env.ada, home, "lost.pdf", "2").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let dir = tempfile::tempdir().unwrap();
    env.cloud.backups.create(dir.path(), KEY).await.unwrap();

    let (cloud, database, _data) = open_cloud().await;
    cloud.backups.restore(dir.path(), KEY).await.unwrap();
    let drive = Host::new(&cloud, without_painter(std::sync::Arc::new(TestVault))).drive;
    cloud.files().trash(env.ada, lost).await.unwrap();
    let by = person(&env, env.ada);
    let anew = drive
        .changes(&by, None, (Some(&start.cursor), 500))
        .await
        .unwrap();
    assert!(anew.anew);
    assert_eq!(changed(&anew), [kept]);

    cloud.files().trash(env.ada, kept).await.unwrap();
    let after = drive
        .changes(&by, None, (Some(&anew.cursor), 500))
        .await
        .unwrap();
    assert_eq!(after.gone, [kept]);

    let roles = store::plugin_roles(&cloud.db).await.unwrap();
    cloud.db.close().await;
    drop(database);
    let mut admin = env.cloud.db.acquire().await.unwrap();
    store::drop_roles(&mut admin, &roles).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agents_job_leaves_the_persons_job_of_the_same_key() {
    let env = Env::new().await;
    let by_person = person(&env, env.ada);
    let by_agent = Invocation {
        agent_key: Some(7),
        ..by_person.clone()
    };
    let queue = &env.capabilities.work;
    for (by, input) in [(&by_person, "1"), (&by_agent, "2"), (&by_agent, "3")] {
        let wanted = NewJob {
            name: "digest".into(),
            input: input.into(),
            run_at: None,
            key: Some("week".into()),
        };
        let effect = queue.job(by, wanted).await.unwrap();
        queue.apply(by, &[effect]).await.unwrap();
    }

    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        now: now() + 1_000_000,
        running: &running,
        per_plugin: 10,
        limit: 10,
    };
    let claimed = queue.claim(SCOPE, claim).await.unwrap();
    let mut jobs: Vec<_> = claimed
        .iter()
        .filter_map(|one| match &one.work {
            Work::Job { input } => Some((input.clone(), one.agent_key)),
            _ => None,
        })
        .collect();
    jobs.sort();

    assert_eq!(jobs, [("1".to_owned(), None), ("3".to_owned(), Some(7))]);
}

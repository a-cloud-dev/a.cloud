use acloud_base::Ask;
use acloud_base::audit::search;
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use acloud_base::audit::Filter;
use acloud_core::testing::clock::an_hour_behind_this_server;
use acloud_core::users::UserUpdate;
use acloud_platform::{Claim, Delivery, Work, WorkQueue};
use acloud_runtime::{Call, Identity, Val};

use crate::harness::{Env, NOTES, OTHER, SCOPE};

const SECOND: i64 = 1_000_000;
const HOUR: i64 = 3600 * SECOND;

pub fn now() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(elapsed.as_micros()).unwrap()
}

pub async fn claimed(env: &Env, at: i64) -> Vec<Delivery> {
    env.capabilities.prepare_work(SCOPE, at).await.unwrap();
    waiting(env, at).await
}

pub async fn waiting(env: &Env, at: i64) -> Vec<Delivery> {
    let claim = Claim {
        by: "worker-test",
        now: at,
        running: &BTreeMap::new(),
        per_plugin: 100,
        limit: 100,
        helped: &[],
    };
    let mut found = env.capabilities.work.claim(SCOPE, claim).await.unwrap();
    found.sort_by(|a, b| (&a.plugin, &a.name, a.id).cmp(&(&b.plugin, &b.name, b.id)));
    found
}

pub fn listed(found: &[Delivery]) -> Vec<String> {
    found
        .iter()
        .map(|one| {
            let detail = match &one.work {
                Work::Event {
                    source, subject_id, ..
                } => format!("{source} {subject_id}"),
                Work::Job { input } => input.clone(),
                Work::Source { after } => format!("{after:?}"),
                Work::Webhook { about, .. } => about.clone(),
            };
            format!("{} {} {detail}", one.plugin, one.name)
        })
        .collect()
}

async fn assert_nothing_of_a_rollback_is_sent(env: &Env, plugin: &str) {
    let lines = env
        .run(
            plugin,
            env.ada,
            "main",
            &[
                &["begin"],
                &["publish", "page.saved", "page", "p1"],
                &["enqueue", "digest", "1", "", ""],
                &["rollback"],
                &["begin"],
                &["publish", "page.saved", "page", "p2"],
            ],
        )
        .await;
    assert_eq!(lines, ["ok:"; 6]);
    assert_eq!(listed(&claimed(env, now()).await), [""; 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn work_is_sent_when_the_transaction_commits_and_only_then() {
    let env = Env::migrated().await;
    for plugin in [NOTES, OTHER] {
        assert_nothing_of_a_rollback_is_sent(&env, plugin).await;
    }

    let lines = env
        .notes(&[
            &["begin"],
            &["publish", "page.saved", "page", "p3"],
            &["publish", "page.ignored", "page", "p3"],
            &["enqueue", "digest", "3", "", ""],
            &["commit"],
        ])
        .await;
    assert_eq!(lines, ["ok:"; 5]);

    assert_eq!(
        listed(&claimed(&env, now()).await),
        [
            "notes digest 3",
            "notes page.saved notes p3",
            "other page.saved notes p3"
        ]
    );
    assert!(claimed(&env, now()).await.is_empty(), "claimed twice");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_without_a_store_sends_on_commit_and_cannot_speak_for_another() {
    let env = Env::new().await;

    let lines = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[
                &["publish", "page.saved", "page", "p1"],
                &["begin"],
                &["enqueue", "digest", "2", "", ""],
                &["commit"],
            ],
        )
        .await;
    assert_eq!(lines, ["ok:"; 4]);

    assert_eq!(listed(&claimed(&env, now()).await), ["other digest 2"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn jobs_are_declared_and_a_key_replaces_the_waiting_one() {
    let env = Env::new().await;
    let later = (now() + HOUR).to_string();

    let lines = env
        .notes(&[
            &["enqueue", "unknown", "1", "", ""],
            &["enqueue", "digest", "not json", "", ""],
            &["enqueue", "digest", "1", "k", &later],
            &["enqueue", "digest", "2", "k", &later],
            &["enqueue", "digest", "3", "gone", &later],
            &["cancel", "digest", "gone"],
            &["cancel", "digest", "gone"],
            &["begin"],
            &["enqueue", "digest", "4", "pending", &later],
            &["cancel", "digest", "pending"],
            &["commit"],
        ])
        .await;

    assert!(lines[0].starts_with("err:invalid:"), "{lines:?}");
    assert!(lines[1].starts_with("err:invalid:"), "{lines:?}");
    assert_eq!(lines[5..7], ["ok:true", "ok:false"]);
    assert_eq!(lines[9], "ok:true");
    assert!(claimed(&env, now()).await.is_empty(), "not due yet");
    let due = claimed(&env, now() + 2 * HOUR).await;
    let jobs: Vec<String> = listed(&due)
        .into_iter()
        .filter(|line| line.contains("digest"))
        .collect();
    assert_eq!(jobs, ["notes digest 2"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_declared_events_are_published() {
    let env = Env::new().await;

    let lines = env
        .notes(&[&["publish", "page.shredded", "page", "p1"]])
        .await;

    assert!(lines[0].starts_with("err:invalid:"), "{lines:?}");
}

async fn digest(env: &Env, at: i64) -> Option<Delivery> {
    let found = claimed(env, at).await;
    found.into_iter().find(|one| one.name == "digest")
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_work_is_tried_again_with_longer_pauses_and_then_given_up() {
    let env = Env::new().await;
    env.notes(&[&["enqueue", "digest", "1", "", ""]]).await;
    let mut at = now();
    let mut attempts = Vec::new();

    while let Some(one) = digest(&env, at).await {
        attempts.push(one.attempt);
        env.capabilities
            .work
            .failed(&one, "no luck", at)
            .await
            .unwrap();
        if one.attempt == 2 {
            assert!(digest(&env, at + 59 * SECOND).await.is_none(), "too soon");
        }
        at += HOUR;
    }

    assert_eq!(attempts, (1..=10).collect::<Vec<u32>>());
    let filter = Filter {
        action: Some("component.work_failed".into()),
        ..Filter::default()
    };
    let mut connection = env.cloud.base.connection().await.expect("connection");
    let ask = Ask::first(100);
    let found = search(&mut connection, &filter, &ask);
    let audit = found.await.unwrap().items;
    assert_eq!(audit.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_runs_its_job_with_empty_input_once_it_is_due() {
    let env = Env::new().await;
    let start = now();
    assert!(claimed(&env, start).await.is_empty());

    let due = claimed(&env, start + HOUR + 1).await;

    assert_eq!(listed(&due), ["notes hourly ", "other hourly "]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_person_is_announced_to_subscribers() {
    let env = Env::new().await;
    env.cloud
        .users
        .delete(&acloud_core::iam::By::System("test"), env.bob)
        .await
        .unwrap();

    let found = claimed(&env, now()).await;

    let bob = env.bob;
    assert_eq!(
        listed(&found),
        [
            format!("notes person.removed platform {bob}"),
            format!("other person.removed platform {bob}"),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_group_is_announced_once_and_only_when_someone_came_or_went() {
    let env = Env::new().await;
    let pilots = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    let drivers = acloud_core::testing::groups::create(&env.cloud, "Crane drivers")
        .await
        .unwrap()
        .id;
    let told = async |of: &[i64]| {
        let mut found = claimed(&env, now()).await;
        for one in &found {
            env.capabilities.work.done(one).await.unwrap();
        }
        found.retain(|one| one.plugin == NOTES);
        let expected: Vec<String> = of
            .iter()
            .map(|group| format!("notes group.changed platform {group}"))
            .collect();
        assert_eq!(listed(&found), expected);
    };
    told(&[]).await;

    acloud_core::testing::groups::set_members(&env.cloud, pilots, &[env.ada])
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, pilots, &[env.bob])
        .await
        .unwrap();
    told(&[pilots]).await;

    acloud_core::testing::groups::set_members(&env.cloud, pilots, &[env.bob])
        .await
        .unwrap();
    acloud_core::testing::groups::set_memberships(&env.cloud, env.bob, &[pilots])
        .await
        .unwrap();
    told(&[]).await;

    acloud_core::testing::groups::set_memberships(&env.cloud, env.bob, &[pilots, drivers])
        .await
        .unwrap();
    told(&[drivers]).await;

    disable(&env, env.bob).await;
    told(&[pilots, drivers]).await;

    acloud_core::testing::groups::delete(&env.cloud, drivers)
        .await
        .unwrap();
    told(&[]).await;
}

pub async fn disable(env: &Env, person: i64) {
    let found = env.cloud.users.find(person).await.unwrap();
    let update = UserUpdate {
        display_name: found.display_name,
        email: found.email,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    env.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), person, &update)
        .await
        .unwrap();
}

fn handling(env: &Env, input: &str) -> Call {
    let mut call = env.invocation(NOTES, env.ada, "main", &[]);
    call.interface = "acloud:platform/job-handler@1.0.0".into();
    call.function = "handle".into();
    call.args = vec![Val::Record(vec![
        ("name".into(), Val::String("digest".into())),
        ("input".into(), Val::String(input.into())),
        ("attempt".into(), Val::U32(1)),
    ])];
    call.caller.identity = Identity::Service(NOTES.into());
    call
}

#[tokio::test(flavor = "multi_thread")]
async fn a_handler_is_no_person_and_asks_only_about_its_own_resources() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "p1"]]).await;

    let budget = acloud_runtime::Budget {
        timeout: Duration::from_secs(20),
        fuel: 2_000_000_000,
        value_bytes: None,
    };
    let reply = env
        .runtime
        .invoke(
            handling(&env, &format!("report/{}", env.ada)),
            budget,
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();

    let [Val::Result(Err(Some(said)))] = reply.results.as_slice() else {
        panic!("{:?}", reply.results);
    };
    let ada = env.ada;
    let expected = format!("ok:notes|notes ok:{ada} err:denied: err:denied:");
    assert_eq!(**said, Val::String(expected));
}

#[tokio::test(flavor = "multi_thread")]
async fn who_lost_the_claim_on_work_settles_nothing() {
    let env = Env::new().await;
    env.notes(&[&["enqueue", "digest", "1", "", ""]]).await;
    let work = &env.capabilities.work;
    let lost = claimed(&env, now()).await.remove(0);
    let holds = claimed(&env, now() + HOUR).await.remove(0);
    assert_eq!((holds.id, holds.attempt), (lost.id, 2));

    work.done(&lost).await.unwrap();
    work.failed(&lost, "too late", now()).await.unwrap();

    assert!(claimed(&env, now()).await.is_empty());
    work.failed(&holds, "no luck", now()).await.unwrap();
    let again = claimed(&env, now() + HOUR).await;
    assert_eq!(again.first().map(|one| one.attempt), Some(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_time_of_the_work_is_the_time_of_the_database() {
    let env = Env::new().await;
    let late = an_hour_behind_this_server(&env.cloud.owner).await.unwrap();

    let behind = now() - WorkQueue::new(late).now().await.unwrap();

    assert!((behind - HOUR).abs() < 60 * SECOND, "{behind}");
}

#[tokio::test(flavor = "multi_thread")]
async fn work_of_a_server_that_is_gone_is_taken_over_at_once() {
    let env = Env::new().await;
    env.notes(&[&["enqueue", "digest", "1", "", ""]]).await;
    let work = &env.capabilities.work;
    let lost = claimed(&env, now()).await.remove(0);

    assert_eq!(work.release(&["server-other".to_owned()]).await.unwrap(), 0);
    assert!(claimed(&env, now()).await.is_empty());
    assert_eq!(work.release(&["worker-test".to_owned()]).await.unwrap(), 1);

    let holds = claimed(&env, now()).await.remove(0);
    assert_eq!((holds.id, holds.attempt), (lost.id, 2));
    work.done(&lost).await.unwrap();
    assert_eq!(work.release(&["worker-test".to_owned()]).await.unwrap(), 1);
}

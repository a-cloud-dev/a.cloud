use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use acloud_core::testing::filing::Target;
use acloud_core::testing::plugin_store as store;
use acloud_platform::{Claim, Fetches, FileGrant, Work, WorkRest};
use acloud_rights::Error as CapabilityError;
use sqlx::{Connection, PgConnection};

use crate::drive::{MAIN, by, file, folder, give, own_file, root, share};
use crate::harness::{Env, NOTES, OTHER, SCOPE};

const LATER: i64 = 120 * 1_000_000;
const HOUR: i64 = 3600 * 1_000_000;

pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_micros()).unwrap()
}

fn onto(parent_id: i64, name: &str) -> Target {
    Target {
        parent_id,
        name: name.into(),
        is_overwrite: false,
    }
}

pub(crate) async fn heard_at(env: &Env, at: i64) -> Vec<String> {
    env.capabilities.gifts.watch_reading(SCOPE, at).await;
    env.capabilities.prepare_work(SCOPE, at).await.unwrap();
    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        by: "worker-test",
        now: at + 1,
        running: &running,
        per_plugin: 100,
        limit: 100,
        helped: &[],
    };
    let mut heard = Vec::new();
    for one in env.capabilities.work.claim(SCOPE, claim).await.unwrap() {
        if let Work::Event {
            source,
            subject_kind,
            subject_id,
            ..
        } = &one.work
            && source == "platform"
        {
            assert_eq!(one.plugin, NOTES);
            heard.push(format!("{} {subject_kind}:{subject_id}", one.name));
        }
        env.capabilities.work.done(&one).await.unwrap();
    }
    heard.sort();
    heard
}

pub(crate) async fn heard(env: &Env) -> Vec<String> {
    heard_at(env, now()).await
}

async fn rewrite(env: &Env, person: i64, parent: i64, name: &str, text: &str) {
    file(env, person, parent, name, text).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_file_is_heard_once_however_often_it_changed() {
    let env = Env::new().await;
    let ada = env.ada;
    let top = root(&env, ada).await;
    let chosen = own_file(&env, ada, "chosen.txt").await;
    own_file(&env, ada, "other.txt").await;
    give(&env, ada, chosen, false).await.unwrap();
    assert!(heard(&env).await.is_empty());

    rewrite(&env, ada, top, "chosen.txt", "two").await;
    env.capabilities.prepare_work(SCOPE, now()).await.unwrap();
    rewrite(&env, ada, top, "chosen.txt", "three").await;
    rewrite(&env, ada, top, "other.txt", "two").await;

    assert_eq!(heard(&env).await, [format!("file.changed file:{chosen}")]);
    assert!(heard(&env).await.is_empty());
    env.cloud.files().trash(ada, chosen).await.unwrap();
    assert_eq!(heard(&env).await, [format!("file.removed file:{chosen}")]);
    env.cloud.files().restore(ada, chosen).await.unwrap();
    let back = heard_at(&env, now() + LATER).await;
    assert_eq!(back, [format!("file.changed file:{chosen}")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_given_folder_names_the_files_that_changed_inside_it() {
    let env = Env::new().await;
    let ada = env.ada;
    let top = root(&env, ada).await;
    let given = folder(&env, ada, top, "given").await;
    let deep = folder(&env, ada, given, "deep").await;
    let still = file(&env, ada, given, "still.txt", "one").await;
    let inner = file(&env, ada, deep, "inner.txt", "one").await;
    let moving = file(&env, ada, deep, "moving.txt", "one").await;
    give(&env, ada, given, false).await.unwrap();
    assert!(heard(&env).await.is_empty());

    let added = file(&env, ada, deep, "added.txt", "new").await;
    rewrite(&env, ada, deep, "inner.txt", "two").await;
    env.cloud
        .files()
        .relocate(ada, moving, onto(given, "moved.txt"))
        .await
        .unwrap();
    let mut wanted = [added, inner, moving].map(|id| format!("file.changed file:{id}"));
    wanted.sort();
    assert_eq!(heard(&env).await, wanted);

    env.cloud
        .files()
        .relocate(ada, still, onto(top, "still.txt"))
        .await
        .unwrap();
    env.cloud.files().trash(ada, deep).await.unwrap();
    let mut gone = [still, inner, added].map(|id| format!("file.removed file:{id}"));
    gone.sort();
    assert_eq!(heard(&env).await, gone);

    env.cloud.files().trash(ada, given).await.unwrap();
    assert_eq!(
        heard(&env).await,
        [format!("folder.withdrawn folder:{given}")]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_back_the_choice_or_the_right_withdraws_and_says_nothing_after() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let top = root(&env, ada).await;
    let mine = folder(&env, ada, top, "mine").await;
    let shared = folder(&env, ada, top, "shared").await;
    let grant = share(&env, shared, acloud_files::Permissions::READ).await;
    give(&env, ada, mine, false).await.unwrap();
    give(&env, bob, shared, false).await.unwrap();
    assert!(heard(&env).await.is_empty());

    env.capabilities
        .gifts
        .take_back(by(ada), mine)
        .await
        .unwrap();
    assert_eq!(
        heard(&env).await,
        [format!("folder.withdrawn folder:{mine}")]
    );

    env.cloud.shares().delete(ada, grant).await.unwrap();
    let lost = heard_at(&env, now() + LATER).await;
    assert_eq!(lost, [format!("folder.withdrawn folder:{shared}")]);

    rewrite(&env, ada, shared, "secret.txt", "x").await;
    rewrite(&env, ada, mine, "secret.txt", "x").await;
    assert!(heard_at(&env, now() + 2 * LATER).await.is_empty());
}

async fn hourly_jobs(env: &Env, at: i64) -> Vec<String> {
    env.capabilities.prepare_work(SCOPE, at).await.unwrap();
    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        by: "worker-test",
        now: at + 1,
        running: &running,
        per_plugin: 100,
        limit: 100,
        helped: &[],
    };
    let claimed = env.capabilities.work.claim(SCOPE, claim).await.unwrap();
    let mut jobs = Vec::new();
    for one in claimed {
        if matches!(one.work, Work::Job { .. }) {
            jobs.push(one.plugin.clone());
        }
        env.capabilities.work.done(&one).await.unwrap();
    }
    jobs.sort();
    jobs
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_cannot_be_read_holds_up_neither_the_choice_nor_other_work() {
    let env = Env::new().await;
    let ada = env.ada;
    let top = root(&env, ada).await;
    let broken = folder(&env, ada, top, "broken").await;
    file(&env, ada, broken, "a.txt", "one").await;
    let other = own_file(&env, ada, "other.txt").await;
    let mut db = PgConnection::connect(&env.database).await.unwrap();
    store::break_file_walks(&mut db, broken).await.unwrap();

    assert!(give(&env, ada, broken, false).await.is_some());
    give(&env, ada, other, false).await.unwrap();
    rewrite(&env, ada, broken, "a.txt", "two").await;
    assert!(heard(&env).await.is_empty());
    rewrite(&env, ada, top, "other.txt", "two").await;
    assert_eq!(heard(&env).await, [format!("file.changed file:{other}")]);
    let jobs = hourly_jobs(&env, now() + 2 * HOUR).await;
    assert!(jobs.contains(&OTHER.to_owned()), "{jobs:?}");

    store::mend_file_walks(&mut db).await.unwrap();
    assert!(heard(&env).await.is_empty());
    let later = heard_at(&env, now() + 3 * HOUR).await;
    assert_eq!(later, [format!("file.changed folder:{broken}")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_between_the_choice_and_the_first_walk_is_told() {
    let env = Env::new().await;
    let ada = env.ada;
    let top = root(&env, ada).await;
    let given = folder(&env, ada, top, "given").await;
    let single = own_file(&env, ada, "single.txt").await;
    let gone = folder(&env, ada, top, "gone").await;
    for node in [given, single, gone] {
        give(&env, ada, node, false).await.unwrap();
    }

    file(&env, ada, given, "new.txt", "x").await;
    rewrite(&env, ada, top, "single.txt", "two").await;
    env.cloud.files().trash(ada, gone).await.unwrap();

    let mut wanted = [
        format!("file.changed file:{single}"),
        format!("file.changed folder:{given}"),
        format!("folder.withdrawn folder:{gone}"),
    ];
    wanted.sort();
    assert_eq!(heard(&env).await, wanted);
    assert!(heard(&env).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn more_due_folders_than_one_sweep_takes_all_get_their_turn() {
    let env = Env::new().await;
    let ada = env.ada;
    let top = root(&env, ada).await;
    let mut chosen = Vec::new();
    for number in 0..205 {
        let node = file(&env, ada, top, &format!("{number}.txt"), "one").await;
        give(&env, ada, node, false).await.unwrap();
        chosen.push(node);
    }
    env.capabilities.prepare_work(SCOPE, now()).await.unwrap();
    env.capabilities
        .prepare_work(SCOPE, now() + 1)
        .await
        .unwrap();

    for number in 0..205 {
        rewrite(&env, ada, top, &format!("{number}.txt"), "two").await;
    }
    env.capabilities
        .prepare_work(SCOPE, now() + LATER)
        .await
        .unwrap();
    let mut heard = heard_at(&env, now() + 2 * LATER).await;
    loop {
        let more = heard_at(&env, now() + 2 * LATER).await;
        if more.is_empty() {
            break;
        }
        heard.extend(more);
    }
    heard.sort();
    heard.dedup();
    assert_eq!(heard.len(), chosen.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_given_by_opening_is_dropped_after_90_days_and_a_chosen_one_stays() {
    let env = Env::new().await;
    let ada = env.ada;
    let opened = own_file(&env, ada, "opened.txt").await;
    let chosen = own_file(&env, ada, "chosen.txt").await;
    give(&env, ada, chosen, true).await.unwrap();
    for node in [opened, chosen] {
        let wanted = FileGrant {
            node,
            can_write: false,
        };
        let given = env.capabilities.gifts.give_opened(by(ada), wanted).await;
        assert!(given.unwrap().is_some());
    }

    for (days, left) in [(89, 2), (91, 1)] {
        let later = now() + days * 24 * HOUR;
        env.capabilities.prepare_work(SCOPE, later).await.unwrap();
        let given = env.capabilities.gifts.given_by(MAIN, ada).await.unwrap();
        assert_eq!(given.len(), left, "after {days} days");
        assert!(
            given
                .iter()
                .any(|one| one.node_id == chosen && one.can_write)
        );
    }
}

async fn heard_while_resting(env: &Env, rest: &WorkRest) -> Vec<String> {
    let mut found = Vec::new();
    let look = async {
        found = heard(env).await;
        Ok::<_, CapabilityError>(())
    };
    let watched = (&env.capabilities.work, &env.capabilities.gifts);
    rest.turn(watched, (SCOPE, now(), &Fetches::default()), look)
        .await
        .unwrap();
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_at_rest_hears_a_change_in_a_given_folder_at_once() {
    let env = Env::new().await;
    let ada = env.ada;
    let top = root(&env, ada).await;
    let given = folder(&env, ada, top, "given").await;
    let rest = Arc::new(WorkRest::default());
    let following = tokio::spawn({
        let (rest, capabilities) = (rest.clone(), env.capabilities.clone());
        async move { rest.follow(&capabilities.work).await }
    });
    give(&env, ada, given, false).await.unwrap();
    while !rest.is_listening() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    for _ in 0..10 {
        assert!(heard_while_resting(&env, &rest).await.is_empty());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let added = file(&env, ada, given, "added.txt", "new").await;

    assert_eq!(
        heard_while_resting(&env, &rest).await,
        [format!("file.changed file:{added}")]
    );
    following.abort();
}

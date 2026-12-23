use std::time::{SystemTime, UNIX_EPOCH};

use acloud_core::capabilities::{Claim, Work};
use acloud_core::files::Target;

use crate::drive::{by, file, folder, give, own_file, root, share};
use crate::harness::{Env, NOTES, SCOPE};

const LATER: i64 = 120 * 1_000_000;

fn now() -> i64 {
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

async fn heard_at(env: &Env, at: i64) -> Vec<String> {
    env.capabilities.prepare_work(SCOPE, at).await.unwrap();
    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        now: at + 1,
        running: &running,
        per_plugin: 100,
        limit: 100,
    };
    let mut heard = Vec::new();
    for one in env.capabilities.claim_work(SCOPE, claim).await.unwrap() {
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
        env.capabilities.work_done(&one).await.unwrap();
    }
    heard.sort();
    heard
}

async fn heard(env: &Env) -> Vec<String> {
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
    env.cloud.files.trash(ada, chosen).await.unwrap();
    assert_eq!(heard(&env).await, [format!("file.removed file:{chosen}")]);
    env.cloud.files.restore(ada, chosen).await.unwrap();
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
        .files
        .relocate(ada, moving, onto(given, "moved.txt"))
        .await
        .unwrap();
    let mut wanted = [added, inner, moving].map(|id| format!("file.changed file:{id}"));
    wanted.sort();
    assert_eq!(heard(&env).await, wanted);

    env.cloud
        .files
        .relocate(ada, still, onto(top, "still.txt"))
        .await
        .unwrap();
    env.cloud.files.trash(ada, deep).await.unwrap();
    let mut gone = [still, inner, added].map(|id| format!("file.removed file:{id}"));
    gone.sort();
    assert_eq!(heard(&env).await, gone);

    env.cloud.files.trash(ada, given).await.unwrap();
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
    let grant = share(&env, shared, acloud_core::files::Permissions::READ).await;
    give(&env, ada, mine, false).await.unwrap();
    give(&env, bob, shared, false).await.unwrap();
    assert!(heard(&env).await.is_empty());

    env.capabilities
        .take_back_file(by(ada), mine)
        .await
        .unwrap();
    assert_eq!(
        heard(&env).await,
        [format!("folder.withdrawn folder:{mine}")]
    );

    env.cloud.shares.delete(ada, grant).await.unwrap();
    let lost = heard_at(&env, now() + LATER).await;
    assert_eq!(lost, [format!("folder.withdrawn folder:{shared}")]);

    rewrite(&env, ada, shared, "secret.txt", "x").await;
    rewrite(&env, ada, mine, "secret.txt", "x").await;
    assert!(heard_at(&env, now() + 2 * LATER).await.is_empty());
}

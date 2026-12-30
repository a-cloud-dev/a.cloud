use acloud_apps::{Change, ComponentGrant};
use acloud_core::iam::By;
use acloud_core::iam::{self, Condition, Effect, RuleFields};
use acloud_core::testing::committed;
use acloud_core::testing::filing::Target;
use acloud_files::Permissions;
use acloud_platform::ChangePage;
use acloud_rights::{Call as Invocation, Principal};

use crate::drive::{background, by, file, folder, root, share};
use crate::harness::{Env, KINDS, NOTES, SCOPE};
use crate::watch::{heard, heard_at, now};

pub(crate) async fn allow(env: &Env, person: i64, with_shared: bool) {
    let kinds = KINDS.map(str::to_owned).to_vec();
    env.capabilities
        .gifts
        .allow_reading(by(person), &Default::default(), kinds, with_shared)
        .await
        .unwrap();
}

pub(crate) async fn since(env: &Env, person: i64, cursor: Option<&str>) -> ChangePage {
    let by = Invocation {
        principal: Principal::User(person),
        ..background(env)
    };
    env.capabilities
        .drive
        .changes(&by, None, (cursor, 500))
        .await
        .unwrap()
}

pub(crate) async fn compare(env: &Env) {
    heard_at(env, now() + 61_000_000).await;
}

pub(crate) fn changed(page: &ChangePage) -> Vec<i64> {
    let mut ids: Vec<i64> = page.changed.iter().map(|entry| entry.id).collect();
    ids.sort_unstable();
    ids
}

#[tokio::test(flavor = "multi_thread")]
async fn new_changed_and_gone_files_are_told_once() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let deep = folder(&env, env.ada, home, "a").await;
    let deeper = folder(&env, env.ada, deep, "b").await;
    let first = file(&env, env.ada, deeper, "one.pdf", "1").await;
    file(&env, env.ada, deeper, "notes.txt", "no").await;
    allow(&env, env.ada, false).await;

    let start = since(&env, env.ada, None).await;
    assert_eq!(changed(&start), [first]);
    assert!(start.gone.is_empty() && !start.more);
    let quiet = since(&env, env.ada, Some(&start.cursor)).await;
    assert!(quiet.changed.is_empty() && quiet.gone.is_empty());
    assert_eq!(quiet.cursor, start.cursor);

    file(&env, env.ada, deeper, "one.pdf", "2").await;
    let second = file(&env, env.ada, home, "two.pdf", "2").await;
    let next = since(&env, env.ada, Some(&start.cursor)).await;
    assert_eq!(changed(&next), [first, second]);

    env.cloud.files().trash(env.ada, deep).await.unwrap();
    let gone = since(&env, env.ada, Some(&next.cursor)).await;
    assert_eq!((changed(&gone), gone.gone), (vec![], vec![first]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_moved_inside_keeps_its_files() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let from = folder(&env, env.ada, home, "from").await;
    let to = folder(&env, env.ada, home, "to").await;
    let node = file(&env, env.ada, from, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let inside = Target {
        parent_id: to,
        name: "one.pdf".into(),
        is_overwrite: false,
    };

    env.cloud
        .files()
        .relocate(env.ada, node, inside)
        .await
        .unwrap();
    let moved = since(&env, env.ada, Some(&start.cursor)).await;

    assert_eq!((changed(&moved), moved.gone), (vec![node], vec![]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_taken_away_is_told_as_gone() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, home, "shared").await;
    let node = file(&env, env.ada, shared, "plan.pdf", "plan").await;
    let share_id = share(&env, shared, Permissions::READ).await;
    allow(&env, env.bob, true).await;
    let start = since(&env, env.bob, None).await;
    assert_eq!(changed(&start), [node]);

    env.cloud.shares().delete(env.ada, share_id).await.unwrap();
    let after = since(&env, env.bob, Some(&start.cursor)).await;

    assert_eq!(after.gone, [node]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_is_nudged_when_something_changed_and_when_reading_ends() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let nudge = format!("reads.changed person:{}", env.ada);

    assert_eq!(heard(&env).await, std::slice::from_ref(&nudge));
    let minute = 61_000_000;
    let quiet = heard_at(&env, now() + minute).await;
    assert!(quiet.is_empty(), "{quiet:?}");

    file(&env, env.ada, home, "two.pdf", "2").await;
    assert_eq!(heard_at(&env, now() + 2 * minute).await, [nudge]);

    env.capabilities
        .gifts
        .take_reading_back(by(env.ada), &Default::default())
        .await
        .unwrap();
    let ended = heard_at(&env, now() + 3 * minute).await;
    assert_eq!(ended, [format!("reading.ended person:{}", env.ada)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_that_takes_reading_away_is_told_as_gone() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let fields = RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(iam::Principal::User(env.ada)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    let by_admin = env.cloud.by(env.ada);

    env.cloud.iam.create_rule(&by_admin, &fields).await.unwrap();
    compare(&env).await;
    let after = since(&env, env.ada, Some(&start.cursor)).await;

    assert_eq!((changed(&after), after.gone), (vec![], vec![node]));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_no_longer_permitted_any_kind_is_told_that_reading_ended() {
    let env = Env::new().await;
    allow(&env, env.ada, false).await;
    for kind in KINDS {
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

    let ended = heard_at(&env, now() + 61_000_000).await;

    assert_eq!(ended, [format!("reading.ended person:{}", env.ada)]);
}

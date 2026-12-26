use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::capabilities::{Invocation, Principal};
use acloud_core::iam::{Condition, Effect, Principal as Whom, RuleFields};
use acloud_core::testing::filing::Target;
use acloud_files::Permissions;
use acloud_platform::testing::outside::host;
use sqlx::postgres::PgPoolOptions;

use crate::drive::{background, file, folder, give, root, share};
use crate::harness::Env;

fn person(env: &Env, person: i64) -> Invocation {
    Invocation {
        principal: Principal::User(person),
        ..background(env)
    }
}

async fn names(env: &Env, asked: &Invocation, folder: i64, after: Option<&str>) -> Vec<String> {
    let folder = folder.to_string();
    let page = env
        .capabilities
        .drive
        .children(asked, Some(&folder), (after, 3))
        .await
        .unwrap();
    assert_eq!(
        page.next.as_deref(),
        page.next
            .as_ref()
            .and_then(|_| page.entries.last())
            .map(|last| last.name.as_str())
    );
    page.entries.into_iter().map(|entry| entry.name).collect()
}

async fn chosen(env: &Env, asked: &Invocation, after: Option<&str>) -> (Vec<i64>, Option<String>) {
    let (grants, next) = env
        .capabilities
        .drive
        .folders(asked, after, 2)
        .await
        .unwrap();
    let found = grants.into_iter().map(|grant| grant.folder.id).collect();
    (found, next)
}

#[tokio::test(flavor = "multi_thread")]
async fn pages_of_a_folder_follow_the_bytes_of_the_names_while_files_change() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let given = folder(&env, env.ada, root, "given").await;
    let mut made = Vec::new();
    for name in ["b", "a10", "Z", "a2", "é", "_x", "a1", "B"] {
        made.push(file(&env, env.ada, given, name, name).await);
    }
    give(&env, env.ada, given, false).await.unwrap();
    let ada = person(&env, env.ada);

    let first = names(&env, &ada, given, None).await;
    assert_eq!(first, ["B", "Z", "_x"]);

    file(&env, env.ada, given, "A", "behind the cursor").await;
    file(&env, env.ada, given, "a0", "ahead of the cursor").await;
    env.cloud.files().trash(env.ada, made[1]).await.unwrap();
    let renamed = Target {
        parent_id: given,
        name: "c".into(),
        is_overwrite: false,
    };
    env.cloud
        .files()
        .relocate(env.ada, made[2], renamed)
        .await
        .unwrap();

    assert_eq!(
        names(&env, &ada, given, Some("_x")).await,
        ["a0", "a1", "a2"]
    );
    assert_eq!(names(&env, &ada, given, Some("a2")).await, ["b", "c", "é"]);
    assert_eq!(names(&env, &ada, given, Some("é")).await, [""; 0]);
    assert_eq!(
        names(&env, &ada, given, Some("a1\0z")).await,
        ["a2", "b", "c"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn chosen_entries_are_paged_past_those_a_person_may_not_see() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let mut ids = Vec::new();
    for name in ["0", "1", "2", "3", "4", "5", "6"] {
        let made = folder(&env, env.ada, root, name).await;
        give(&env, env.ada, made, true).await.unwrap();
        ids.push(made);
    }
    let for_bob = share(&env, ids[1], Permissions::READ).await;
    share(&env, ids[5], Permissions::EDITOR).await;
    share(&env, ids[6], Permissions::READ).await;
    for hidden in [ids[0], ids[2], ids[3]] {
        env.cloud.files().trash(env.ada, hidden).await.unwrap();
    }
    let ada = person(&env, env.ada);
    let bob = person(&env, env.bob);
    let job = background(&env);

    for asked in [&ada, &job] {
        let (found, next) = chosen(&env, asked, None).await;
        assert_eq!(found, [ids[1], ids[4]]);
        assert_eq!(next, Some(ids[4].to_string()));
        let (found, next) = chosen(&env, asked, next.as_deref()).await;
        assert_eq!((found, next), (vec![ids[5], ids[6]], None));
    }

    let (found, next) = chosen(&env, &bob, None).await;
    assert_eq!(found, [ids[1], ids[5]]);
    let (rest, last) = chosen(&env, &bob, next.as_deref()).await;
    assert_eq!((rest, last), (vec![ids[6]], None));

    env.cloud.shares().delete(env.ada, for_bob).await.unwrap();
    assert_eq!(chosen(&env, &bob, None).await, (vec![ids[5], ids[6]], None));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_entry_shows_what_the_person_asking_holds_and_calls_it() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, root, "plans").await;
    let bobs = env.cloud.files().root(env.bob).await.unwrap().node.id;
    folder(&env, env.bob, bobs, "plans").await;
    share(&env, shared, Permissions::READ).await;
    give(&env, env.ada, shared, true).await.unwrap();

    let asked = person(&env, env.bob);
    let ask = env.capabilities.drive.folders(&asked, None, 10);
    let (grants, _) = ask.await.unwrap();
    let found = &grants[0].folder;
    assert_eq!((grants.len(), grants[0].person), (1, env.ada));
    assert_eq!(
        (found.name.as_str(), found.writable),
        ("plans (ada)", false)
    );

    let asked = person(&env, env.ada);
    let ask = env.capabilities.drive.folders(&asked, None, 10);
    let (grants, _) = ask.await.unwrap();
    let found = &grants[0].folder;
    assert_eq!((found.name.as_str(), found.writable), ("plans", true));
}

async fn a_rule_for_a_group_of(env: &Env, person: i64) {
    let group = acloud_core::testing::groups::create(&env.cloud, "keepers")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, group, &[person])
        .await
        .unwrap();
    let fields = RuleFields {
        name: "Keepers may not delete".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.delete".into()],
        principal: Some(Whom::Group(group)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    env.cloud
        .iam
        .create_rule(&env.cloud.by(env.ada), &fields)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn files_are_listed_over_a_single_connection() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let given = folder(&env, env.ada, root, "given").await;
    file(&env, env.ada, given, "letter", "text").await;
    give(&env, env.ada, given, false).await.unwrap();
    a_rule_for_a_group_of(&env, env.ada).await;
    let ada = person(&env, env.ada);
    let narrow = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(3))
        .connect_with((*env.cloud.db.connect_options()).clone())
        .await
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let capabilities = host(&Cloud::with_pool(narrow, dir.path()).unwrap());
    let id = given.to_string();

    let chosen = capabilities.drive.children(&ada, None, (None, 3)).await;
    let inside = capabilities
        .drive
        .children(&ada, Some(&id), (None, 3))
        .await;
    let grants = capabilities.drive.folders(&ada, None, 3).await;

    assert_eq!(chosen.unwrap().entries[0].name, "given");
    assert_eq!(inside.unwrap().entries[0].name, "letter");
    assert_eq!(grants.unwrap().0.len(), 1);
}

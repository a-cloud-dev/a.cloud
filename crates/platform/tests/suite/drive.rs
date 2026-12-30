use acloud_core::testing::filing::Put;
use acloud_core::testing::history::versions;
use acloud_core::testing::locks::lock as take_lock;
use acloud_core::testing::plugin_store as store;
use acloud_files::Permissions;
use acloud_files::blobs::BlobStream;
use acloud_files::locks::NewLock;
use acloud_files::shares::{Grantee, Terms};
use acloud_platform::{CallBlobs, FileGrant, Giving, Keep};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};
use bytes::Bytes;

use crate::harness::{Env, NOTES, OTHER, SCOPE};

pub(crate) const MAIN: &str = "main";

pub(crate) async fn root(env: &Env, person: i64) -> i64 {
    env.cloud.files().root(person).await.unwrap().node.id
}

pub(crate) async fn folder(env: &Env, person: i64, parent: i64, name: &str) -> i64 {
    let files = env.cloud.files();
    files
        .create_dir(person, parent, name)
        .await
        .unwrap()
        .node
        .id
}

pub(crate) async fn file(env: &Env, person: i64, parent: i64, name: &str, text: &str) -> i64 {
    let bytes = Bytes::copy_from_slice(text.as_bytes());
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(bytes)]));
    let blob = env.cloud.blobs.store(stream, None, ()).await.unwrap().0;
    let put = Put::new(parent, name, blob);
    env.cloud
        .files()
        .put(person, put)
        .await
        .unwrap()
        .entry
        .node
        .id
}

pub(crate) async fn own_file(env: &Env, person: i64, name: &str) -> i64 {
    let root = root(env, person).await;
    file(env, person, root, name, "content").await
}

pub(crate) fn by(person: i64) -> Giving<'static> {
    Giving {
        scope: SCOPE,
        tenant: MAIN,
        plugin: NOTES,
        person,
    }
}

pub(crate) async fn give(env: &Env, person: i64, node: i64, can_write: bool) -> Option<FileGrant> {
    let wanted = FileGrant { node, can_write };
    env.capabilities
        .gifts
        .give_chosen(by(person), wanted)
        .await
        .unwrap()
}

pub(crate) async fn share(env: &Env, node: i64, permissions: Permissions) -> i64 {
    let terms = Terms {
        permissions,
        expires_at: None,
        password: None,
    };
    env.cloud
        .shares()
        .create(env.ada, node, Grantee::Person(env.bob), terms)
        .await
        .unwrap()
        .id
}

async fn ask(env: &Env, person: i64, step: &[&str]) -> String {
    env.run(NOTES, person, MAIN, &[step]).await.remove(0)
}

async fn get(env: &Env, person: i64, node: i64) -> String {
    ask(env, person, &["file-get", &node.to_string()]).await
}

pub(crate) fn background(env: &Env) -> Invocation {
    Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: MAIN.into(),
        plugin: NOTES.into(),
        digest: blake3::hash(crate::guest::guest()).to_hex().to_string(),
        principal: Principal::Service("job".into()),
        agent_key: None,
        is_unattended: true,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_number_nobody_chose_is_refused_whoever_owns_the_file() {
    let env = Env::new().await;
    let mine = own_file(&env, env.ada, "mine.txt").await;
    let theirs = own_file(&env, env.bob, "theirs.txt").await;

    for node in [mine, theirs, 999_999] {
        assert_eq!(get(&env, env.ada, node).await, "err:not-found:");
        let opened = ask(&env, env.ada, &["file-open", &node.to_string()]).await;
        assert_eq!(opened, "err:not-found:");
    }
    let chosen = env.capabilities.gifts.give_chosen(
        by(env.ada),
        FileGrant {
            node: theirs,
            can_write: false,
        },
    );
    assert!(matches!(chosen.await, Err(CapabilityError::NotFound)));

    give(&env, env.ada, mine, false).await.unwrap();
    let found = get(&env, env.ada, mine).await;
    assert!(
        found.starts_with("ok:file:") && found.ends_with(":ro"),
        "{found}"
    );
    let id = mine.to_string();
    let step: &[&str] = &["file-get", &id];
    let elsewhere = env.run(OTHER, env.ada, MAIN, &[step]).await;
    assert_eq!(elsewhere, ["err:not-found:"]);
    let other_tenant = Invocation {
        tenant: "elsewhere".into(),
        principal: Principal::User(env.ada),
        agent_key: None,
        is_unattended: false,
        ..background(&env)
    };
    let refused = env
        .capabilities
        .drive
        .entry(&other_tenant, &mine.to_string())
        .await;
    assert!(matches!(refused, Err(CapabilityError::NotFound)));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_opened_file_is_read_in_this_call_and_cannot_be_kept() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "notes.txt").await;
    give(&env, env.ada, node, false).await.unwrap();

    let lines = env
        .notes(&[&["file-open", &node.to_string()], &["keep-last"]])
        .await;

    assert!(
        lines[0].ends_with(" notes.txt text/plain 7"),
        "{}",
        lines[0]
    );
    assert_eq!(lines[1], "err:denied:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_taken_away_or_a_choice_taken_back_works_on_the_very_next_call() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, root, "shared").await;
    let node = file(&env, env.ada, shared, "plan.txt", "plan").await;
    let share_id = share(&env, shared, Permissions::READ).await;

    give(&env, env.bob, node, false).await.unwrap();
    assert!(get(&env, env.bob, node).await.starts_with("ok:file:"));
    env.cloud.shares().delete(env.ada, share_id).await.unwrap();
    assert_eq!(get(&env, env.bob, node).await, "err:not-found:");
    assert_eq!(get(&env, env.ada, node).await, "err:not-found:");

    give(&env, env.ada, node, false).await.unwrap();
    assert!(get(&env, env.ada, node).await.starts_with("ok:file:"));
    env.capabilities
        .gifts
        .take_back(by(env.ada), node)
        .await
        .unwrap();
    assert_eq!(get(&env, env.ada, node).await, "err:not-found:");
    let audit = store::audit_text(&env.cloud.db).await.unwrap();
    assert!(audit.contains("component.file.give"));
    assert!(audit.contains("component.file.take_back"));
}

#[tokio::test(flavor = "multi_thread")]
async fn one_persons_choice_widens_nobody_elses_rights() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "salary.txt").await;
    give(&env, env.ada, node, true).await.unwrap();

    assert_eq!(get(&env, env.bob, node).await, "err:not-found:");
    share(&env, node, Permissions::READ).await;
    let seen = get(&env, env.bob, node).await;
    assert!(seen.ends_with(":ro"), "{seen}");
    let forced = give(&env, env.bob, node, true).await.unwrap();
    assert!(!forced.can_write);
    let lines = env
        .run(
            NOTES,
            env.bob,
            MAIN,
            &[
                &["upload", "n.txt", "changed"],
                &["file-replace", &node.to_string(), "any"],
            ],
        )
        .await;
    assert_eq!(lines[1], "err:denied:");
}

async fn etag(env: &Env, node: i64) -> String {
    let entry = env.cloud.files().find(env.ada, node).await;
    entry.unwrap().node.etag
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_needs_the_write_choice_the_expected_version_and_no_foreign_lock() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let given = folder(&env, env.ada, root, "given").await;
    let node = file(&env, env.ada, given, "a.txt", "one").await;
    let id = node.to_string();
    let folder_id = given.to_string();
    give(&env, env.ada, given, false).await.unwrap();
    let upload: &[&str] = &["upload", "x", "two"];
    let create: &[&str] = &["file-create", &folder_id, "b.txt"];
    let denied = env.notes(&[upload, create]).await;
    assert_eq!(denied[1], "err:denied:");

    give(&env, env.ada, given, true).await.unwrap();
    let version = etag(&env, node).await;
    let lines = env
        .notes(&[
            upload,
            &["file-replace", &id, "stale"],
            &["file-replace", &id, &version],
            create,
            create,
            &["file-create", &folder_id, "../b"],
            &["begin"],
            create,
        ])
        .await;
    assert_eq!(lines[1], "err:conflict:the version changed");
    assert!(
        lines[2].starts_with("ok:file:") && lines[2].ends_with(":rw"),
        "{}",
        lines[2]
    );
    assert!(lines[3].starts_with("ok:file:"), "{}", lines[3]);
    assert_eq!(lines[4], "err:conflict:the name is taken");
    assert!(lines[5].starts_with("err:invalid:"), "{}", lines[5]);
    assert_eq!(lines[7], "err:invalid:not inside a transaction");
    assert_eq!(versions(&env.cloud, env.ada, node).await.unwrap().len(), 1);

    share(&env, given, Permissions::EDITOR).await;
    give(&env, env.bob, node, true).await.unwrap();
    let lock = NewLock {
        node_id: node,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "ada",
        timeout: 600,
    };
    take_lock(&env.cloud, env.ada, &lock).await.unwrap();
    let version = etag(&env, node).await;
    let locked = env
        .run(
            NOTES,
            env.bob,
            MAIN,
            &[upload, &["file-replace", &id, &version]],
        )
        .await;
    assert_eq!(locked[1], "err:conflict:the file is locked");
}

#[tokio::test(flavor = "multi_thread")]
async fn autosaves_replace_the_running_version_and_a_kept_version_stays() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "a.txt").await;
    let id = node.to_string();
    give(&env, env.ada, node, true).await.unwrap();

    let after_first = save(&env, node, &id, "file-autosave", "typing 1").await;
    let after_second = save(&env, node, &id, "file-autosave", "typing 2").await;
    assert_eq!((after_first, after_second), (1, 1));

    assert_eq!(save(&env, node, &id, "file-replace", "kept").await, 2);
    assert_eq!(save(&env, node, &id, "file-autosave", "typing 3").await, 3);
    assert_eq!(save(&env, node, &id, "file-autosave", "typing 4").await, 3);

    let sizes: Vec<i64> = versions(&env.cloud, env.ada, node)
        .await
        .unwrap()
        .iter()
        .map(|version| version.size)
        .collect();
    assert_eq!(sizes, [4, 8, 7]);
}

async fn save(env: &Env, node: i64, id: &str, step: &str, text: &str) -> usize {
    let found = env.cloud.files().find(env.ada, node).await.unwrap();
    let upload: &[&str] = &["upload", "x", text];
    let lines = env.notes(&[upload, &[step, id, &found.node.etag]]).await;
    assert!(lines[1].starts_with("ok:file:"), "{}", lines[1]);
    versions(&env.cloud, env.ada, node).await.unwrap().len()
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_person_only_given_folders_are_read() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let given = folder(&env, env.ada, root, "given").await;
    let inside = file(&env, env.ada, given, "in.txt", "in").await;
    let single = own_file(&env, env.ada, "single.txt").await;
    give(&env, env.ada, given, true).await.unwrap();
    give(&env, env.ada, single, true).await.unwrap();
    let job = background(&env);
    let capabilities = &env.capabilities;

    let found = capabilities.drive.entry(&job, &inside.to_string()).await;
    assert!(!found.unwrap().writable);
    let refused = capabilities.drive.entry(&job, &single.to_string()).await;
    assert!(matches!(refused, Err(CapabilityError::NotFound)));
    let listed = capabilities.drive.children(&job, None, (None, 10)).await;
    assert_eq!(listed.unwrap().entries.len(), 1);
    let (grants, _) = capabilities.drive.folders(&job, None, 10).await.unwrap();
    assert_eq!((grants.len(), grants[0].person), (1, env.ada));
    let changed = capabilities
        .drive
        .replace(
            &job,
            &inside.to_string(),
            ("x", "y", Keep::Version),
            &CallBlobs::default(),
        )
        .await;
    assert!(matches!(changed, Err(CapabilityError::Denied)));

    env.cloud.files().trash(env.ada, given).await.unwrap();
    let gone = capabilities.drive.entry(&job, &inside.to_string()).await;
    assert!(matches!(gone, Err(CapabilityError::NotFound)));
    assert_eq!(get(&env, env.ada, inside).await, "err:not-found:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_given_folder_is_listed_in_pages_and_never_the_whole_home() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let given = folder(&env, env.ada, root, "given").await;
    for name in ["c", "a", "b"] {
        file(&env, env.ada, given, name, name).await;
    }
    let home = env.capabilities.gifts.give_chosen(
        by(env.ada),
        FileGrant {
            node: root,
            can_write: false,
        },
    );
    assert!(matches!(home.await, Err(CapabilityError::Denied)));
    give(&env, env.ada, given, false).await.unwrap();
    let id = given.to_string();

    let first = ask(&env, env.ada, &["file-list", &id, "-", "2"]).await;
    let rest = ask(&env, env.ada, &["file-list", &id, "b", "2"]).await;
    let granted = ask(&env, env.ada, &["file-granted"]).await;

    assert!(first.contains(":a:") && first.contains(":b:") && first.ends_with(">b"));
    assert!(rest.contains(":c:") && rest.ends_with('>'), "{rest}");
    assert_eq!(granted, format!("ok:given@{}", env.ada));
}

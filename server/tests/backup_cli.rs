#![expect(clippy::expect_used)]

use crate::support;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use acloud_core::testing::filing::Put;
use acloud_core::users::NewUser;
use acloud_core::{Cloud, CloudConfig};

pub(crate) fn run(database: &str, data: &Path, arguments: &[&str]) -> bool {
    run_with(database, data, None, arguments)
}

fn run_with(database: &str, data: &Path, key: Option<&str>, arguments: &[&str]) -> bool {
    Command::new(env!("CARGO_BIN_EXE_acloud"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_clear()
        .envs(key.map(|key| ("APP_KEY", key)))
        .env("DATABASE_URL", database)
        .env("DATA_DIR", data)
        .env("APP_URL", "https://cloud.example.test")
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .args(arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("run the binary")
        .success()
}

fn key_of(data: &Path) -> String {
    let file = data.join("app.key");
    if !file.exists() {
        let fresh = laravel::crypt::Encrypter::generate_key(laravel::crypt::Cipher::Aes256Cbc);
        std::fs::create_dir_all(data).expect("data directory");
        std::fs::write(&file, fresh).expect("write the key");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).expect("mode");
    }
    std::fs::read_to_string(&file)
        .expect("key")
        .trim()
        .to_owned()
}

pub(crate) async fn open(database: &str, data: &Path) -> Cloud {
    app::services::open(CloudConfig {
        database_url: database.to_owned(),
        data: data.to_path_buf(),
        max_connections: 4,
        app_key: key_of(data),
    })
    .await
    .expect("open the cloud")
}

async fn store(cloud: &Cloud, user: i64, parent: i64, name: &str, body: &[u8]) -> i64 {
    let chunks =
        futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::copy_from_slice(body))]);
    let blob = cloud.blobs.store(chunks, None, ()).await.expect("blob").0;
    cloud
        .files()
        .put(user, Put::new(parent, name, blob))
        .await
        .expect("put")
        .entry
        .node
        .id
}

fn scratch(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("acloud-{label}-{}", laravel::str::random(10)))
}

async fn fill(source: &Cloud) -> (i64, Vec<(i64, Vec<u8>)>) {
    let user = source
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: "alice".to_owned(),
                display_name: "Alice".to_owned(),
                email: None,
                password: support::PASSWORD.to_owned(),
                is_admin: true,
                quota_bytes: None,
            },
        )
        .await
        .expect("user");
    let root = source.files().root(user.id).await.expect("root").node.id;
    let folder = source
        .files()
        .create_dir(user.id, root, "docs")
        .await
        .expect("folder")
        .node
        .id;
    let mut expected = Vec::new();
    for index in 0..25_u8 {
        let body: Vec<u8> = (0..=u8::MAX)
            .cycle()
            .skip(usize::from(index))
            .take(70_000 + usize::from(index))
            .collect();
        let id = store(source, user.id, folder, &format!("file-{index}.bin"), &body).await;
        expected.push((id, body));
    }
    store(source, user.id, folder, "file-3.bin", b"a newer revision").await;
    (user.id, expected)
}

async fn compare(source: &Cloud, target: &Cloud, user: i64, expected: &[(i64, Vec<u8>)]) {
    let restored_root = target.files().root(user).await.expect("restored root");
    assert_eq!(
        restored_root.node.etag,
        source.files().root(user).await.expect("root").node.etag
    );
    for (id, body) in expected {
        let theirs = source.files().find(user, *id).await.expect("original");
        let ours = target.files().find(user, *id).await.expect("restored");
        assert_eq!(ours.node, theirs.node);
        let blob = ours.node.content().expect("content");
        let path = target.blobs.local(blob).await.expect("path");
        let on_disk = std::fs::read(path).expect("read the restored file");
        if ours.node.name == "file-3.bin" {
            assert_eq!(on_disk, b"a newer revision");
        } else {
            assert_eq!(&on_disk, body);
        }
    }
    let versions = acloud_core::testing::history::versions(target, user, expected[3].0)
        .await
        .expect("versions");
    assert_eq!(versions.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backup_command_restores_every_file_into_an_empty_instance() {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let source_db = support::empty_database(&base)
        .await
        .expect("source database");
    let target_db = support::empty_database(&base)
        .await
        .expect("target database");
    let (source_data, target_data, backup) =
        (scratch("source"), scratch("target"), scratch("backup"));
    let source = open(&source_db, &source_data).await;
    let (user, expected) = fill(&source).await;

    assert!(run(
        &source_db,
        &source_data,
        &["backup:create", &backup.to_string_lossy()]
    ));
    assert!(!run(
        &source_db,
        &source_data,
        &["backup:create", &backup.to_string_lossy()]
    ));
    assert!(run(
        &target_db,
        &target_data,
        &["backup:restore", &backup.to_string_lossy()]
    ));
    assert!(!run(
        &target_db,
        &target_data,
        &["backup:restore", &backup.to_string_lossy()]
    ));

    compare(
        &source,
        &open(&target_db, &target_data).await,
        user,
        &expected,
    )
    .await;
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

fn every_path(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![root.to_path_buf()];
    for entry in std::fs::read_dir(root).expect("directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            found.extend(every_path(&path));
        } else {
            found.push(path);
        }
    }
    found
}

async fn account_with_two_factor(database: &str, data: &Path, key_file: &Path) -> i64 {
    let cloud = open(database, data).await;
    let user = cloud
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: "carol".to_owned(),
                display_name: "Carol".to_owned(),
                email: None,
                password: support::PASSWORD.to_owned(),
                is_admin: true,
                quota_bytes: None,
            },
        )
        .await
        .expect("user");
    let key = std::fs::read_to_string(key_file).expect("key");
    let sealed =
        laravel::crypt::Encrypter::new(key.trim().as_bytes(), laravel::crypt::Cipher::Aes256Cbc)
            .expect("encrypter")
            .encrypt_string(&app::identity::totp::new_secret())
            .expect("seal");
    cloud
        .identity
        .factors
        .begin_totp(user.id, &sealed)
        .await
        .expect("begin");
    cloud
        .identity
        .factors
        .confirm_totp(user.id, 1)
        .await
        .expect("confirm");
    user.id
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backup_carries_the_key_privately_and_two_factor_works_after_the_restore() {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let source_db = support::empty_database(&base)
        .await
        .expect("source database");
    let target_db = support::empty_database(&base)
        .await
        .expect("target database");
    let (source_data, target_data) = (scratch("source"), scratch("target"));
    let (warmup, backup) = (scratch("warmup"), scratch("backup"));
    assert!(run(
        &source_db,
        &source_data,
        &["backup:create", &warmup.to_string_lossy()]
    ));
    let user =
        account_with_two_factor(&source_db, &source_data, &source_data.join("app.key")).await;

    assert!(run(
        &source_db,
        &source_data,
        &["backup:create", &backup.to_string_lossy()]
    ));

    assert_eq!(mode(&backup), 0o700);
    for path in every_path(&backup) {
        let expected = if path.is_dir() { 0o700 } else { 0o600 };
        assert_eq!(mode(&path), expected, "{}", path.display());
    }
    assert!(backup.join("app.key").exists());
    assert!(run(
        &target_db,
        &target_data,
        &["backup:restore", &backup.to_string_lossy()]
    ));
    let source_key = std::fs::read_to_string(source_data.join("app.key")).expect("source key");
    let target_key_file = target_data.join("app.key");
    assert_eq!(
        std::fs::read_to_string(&target_key_file).expect("target key"),
        source_key
    );
    assert_eq!(mode(&target_key_file), 0o600);

    let target = open(&target_db, &target_data).await;
    let state = target
        .identity
        .factors
        .totp(user)
        .await
        .expect("totp")
        .expect("enrolled");
    let secret = laravel::crypt::Encrypter::new(
        source_key.trim().as_bytes(),
        laravel::crypt::Cipher::Aes256Cbc,
    )
    .expect("encrypter")
    .decrypt_string(&state.sealed_secret)
    .expect("the restored instance can read the sealed secret");
    let clock = app::identity::totp::totp(&secret, "a.cloud", "carol").expect("totp");
    let now = u64::try_from(acloud_base::secret::unix_now()).expect("time");
    let code = clock.generate(now).to_string();
    assert!(app::identity::totp::matching_step(&clock, &code, now).is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_from_the_environment_stays_out_of_the_backup_and_a_wrong_key_is_refused() {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let source_db = support::empty_database(&base)
        .await
        .expect("source database");
    let target_db = support::empty_database(&base)
        .await
        .expect("target database");
    let (source_data, target_data, backup) =
        (scratch("source"), scratch("target"), scratch("backup"));
    let key = laravel::crypt::Encrypter::generate_key(laravel::crypt::Cipher::Aes256Cbc);
    let other = laravel::crypt::Encrypter::generate_key(laravel::crypt::Cipher::Aes256Cbc);
    let path = backup.to_string_lossy().into_owned();

    assert!(run_with(
        &source_db,
        &source_data,
        Some(&key),
        &["backup:create", &path]
    ));

    assert!(!backup.join("app.key").exists());
    let manifest = std::fs::read_to_string(backup.join("manifest.json")).expect("manifest");
    assert!(manifest.replace(' ', "").contains("\"key_included\":false"));
    assert!(!manifest.contains(key.trim()));
    assert!(!run_with(
        &target_db,
        &target_data,
        Some(&other),
        &["backup:restore", &path]
    ));
    assert!(!run(&target_db, &target_data, &["backup:restore", &path]));
    assert!(run_with(
        &target_db,
        &target_data,
        Some(&key),
        &["backup:restore", &path]
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_of_a_running_installation_restores_into_a_database_without_the_framework_schema()
{
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let source_db = support::empty_database(&base)
        .await
        .expect("source database");
    let target_db = support::empty_database(&base)
        .await
        .expect("target database");
    let (source_data, target_data, backup) =
        (scratch("source"), scratch("target"), scratch("backup"));
    let source = open(&source_db, &source_data).await;
    let (user, expected) = fill(&source).await;

    assert!(run(&source_db, &source_data, &["migrate", "--force"]));
    assert!(run(
        &source_db,
        &source_data,
        &["backup:create", &backup.to_string_lossy()]
    ));
    assert!(run(
        &target_db,
        &target_data,
        &["backup:restore", &backup.to_string_lossy()]
    ));

    compare(
        &source,
        &open(&target_db, &target_data).await,
        user,
        &expected,
    )
    .await;
}

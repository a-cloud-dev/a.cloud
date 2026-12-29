#![expect(clippy::expect_used)]

use std::path::Path;
use std::process::Command;

use acloud_core::testing::create_database;
use acloud_core::users::NewUser;
use acloud_core::{Cloud, CloudConfig};
use laravel::crypt::{Cipher, Encrypter};

use crate::support;

const SECRET: &str = "a secret of two-factor sign-in";

struct Keys<'a>(&'a str, &'a str);

fn run(database: &str, data: &Path, Keys(key, former): Keys<'_>, command: &str) -> (bool, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_acloud"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_clear()
        .env("APP_KEY", key)
        .env("APP_PREVIOUS_KEYS", former)
        .env("DATABASE_URL", database)
        .env("DATA_DIR", data)
        .env("APP_URL", "https://cloud.example.test")
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .arg(command)
        .output()
        .expect("run the binary");
    let said = [done.stdout, done.stderr].concat();
    (
        done.status.success(),
        String::from_utf8_lossy(&said).into_owned(),
    )
}

async fn open(database: &str, data: &Path, key: &str) -> Cloud {
    app::services::open(CloudConfig {
        database_url: database.to_owned(),
        data: data.to_path_buf(),
        max_connections: 2,
        app_key: key.to_owned(),
    })
    .await
    .expect("open the cloud")
}

async fn close(cloud: Cloud) {
    cloud.db.close().await;
    cloud.owner.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_with_a_new_key_seals_what_the_old_one_sealed_and_needs_the_old_one_no_more() {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let database = create_database(&base).await.expect("database");
    let data = tempfile::tempdir().expect("data");
    let [old, new] = [(); 2].map(|()| Encrypter::generate_key(Cipher::Aes256Cbc));
    let of = |key: &str| Encrypter::new(key, Cipher::Aes256Cbc).expect("key");

    let cloud = open(&database.url, data.path(), &old).await;
    let person = cloud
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
    let sealed = of(&old).encrypt_string(SECRET).expect("seal");
    let factors = &cloud.identity.factors;
    factors.begin_totp(person.id, &sealed).await.expect("totp");
    close(cloud).await;

    let check =
        |key: &str, former: &str| run(&database.url, data.path(), Keys(key, former), "key:check");
    let (is_open, said) = check(&new, "");
    assert!(!is_open && said.contains("1 stored secrets"), "{said}");
    let (is_open, said) = check(&new, &old);
    assert!(is_open, "{said}");
    assert!(said.contains("remove APP_PREVIOUS_KEYS"), "{said}");
    assert!(!said.contains(&old) && !said.contains(&new));

    let cloud = open(&database.url, data.path(), &new).await;
    let state = cloud.identity.factors.totp(person.id).await.expect("read");
    let kept = state.expect("kept").sealed_secret;
    close(cloud).await;
    assert!(of(&old).decrypt_string(&kept).is_err());
    assert_eq!(of(&new).decrypt_string(&kept).expect("opens"), SECRET);
    let (is_open, said) = check(&new, "");
    assert!(is_open, "{said}");
}

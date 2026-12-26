use std::process::Command;

use crate::support;
use acloud_core::testing::aging::{forget_newest_migration, newest_migration};
use laravel::crypt::{Cipher, Encrypter};

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_never_changes_the_database_of_an_older_version() -> laravel::Result<()> {
    let base = std::env::var("DATABASE_URL")?;
    let database = support::empty_database(&base).await?;
    let data = tempfile::tempdir()?;
    let backup = data.path().join("backup");
    let key = Encrypter::generate_key(Cipher::Aes256Cbc);
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_acloud"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env_clear()
            .env("APP_KEY", &key)
            .env("DATABASE_URL", &database)
            .env("DATA_DIR", data.path())
            .env("APP_URL", "https://cloud.example.test")
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .args(arguments)
            .output()
    };
    let target = backup.to_string_lossy();
    let first = data.path().join("first");
    assert!(
        run(&["backup:create", &first.to_string_lossy()])?
            .status
            .success()
    );
    let missing = forget_newest_migration(&database).await?;

    let refused = run(&["backup:create", &target])?;

    let said = [refused.stdout, refused.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(said.contains("older version"), "{said}");
    assert!(
        newest_migration(&database)
            .await?
            .is_none_or(|newest| newest < missing)
    );
    assert!(!backup.exists());
    Ok(())
}

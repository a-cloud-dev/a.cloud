use std::io::Write;
use std::process::Command;
use std::time::Duration;

use acloud_base::Error;
use acloud_files::blobs::{Name, RemoteBlobs};
use acloud_s3::testing::real::RealStore;
use acloud_s3::testing::{Bucket, Flaw, config};
use acloud_s3::{S3BlobStore, S3Config, S3Limits};

use super::front::encrypted;

const HASH: &str = "0123456789012345678901234567890123456789012345678901234567890123";
const BLOB: Name<'static> = Name::Blob(HASH);
const TRUSTED: &str = "SSL_CERT_FILE";
const ENDPOINT: &str = "ENCRYPTED_ENDPOINT";

async fn put(settings: S3Config) -> anyhow::Result<acloud_base::Result<()>> {
    let limits = S3Limits {
        idle: Duration::from_secs(20),
        ..S3Limits::default()
    };
    let store = S3BlobStore::new(settings, limits)?;
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(b"behind a certificate")?;
    Ok(store.put(BLOB, file.path()).await)
}

fn again_trusting(test: &str, endpoint: &str, certificate: &str) -> anyhow::Result<bool> {
    let mut trusted = tempfile::NamedTempFile::new()?;
    trusted.write_all(certificate.as_bytes())?;
    let ended = Command::new(std::env::current_exe()?)
        .args(["--exact", test, "--include-ignored"])
        .env(ENDPOINT, endpoint)
        .env(TRUSTED, trusted.path())
        .status()?;
    Ok(ended.success())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_certificate_the_machine_trusts_is_accepted() -> anyhow::Result<()> {
    if let Ok(endpoint) = std::env::var(ENDPOINT) {
        put(config(endpoint)).await??;
        return Ok(());
    }
    let bucket = Bucket::new(0, Flaw::Nothing);
    let front = encrypted(&bucket.serve().await?).await?;

    let refused = put(config(front.endpoint.clone())).await?;

    assert!(matches!(refused, Err(Error::Storage { is_write: true })));
    assert!(bucket.sizes().is_empty());
    let test = "encrypted::only_a_certificate_the_machine_trusts_is_accepted";
    assert!(again_trusting(test, &front.endpoint, &front.certificate)?);
    assert_eq!(bucket.sizes(), [20]);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn a_real_store_behind_a_certificate_is_reached_only_with_trust() -> anyhow::Result<()> {
    let real = RealStore::from_environment("certificate")?;
    let mut settings = real.config.clone();
    if let Ok(endpoint) = std::env::var(ENDPOINT) {
        settings.endpoint = endpoint;
        "behind a certificate".clone_into(&mut settings.prefix);
        put(settings.clone()).await??;
        let store = S3BlobStore::new(settings, S3Limits::default())?;
        assert_eq!(store.fetch(BLOB).await?.0, 20);
        return Ok(store.delete(BLOB).await?);
    }
    let front = encrypted(&settings.endpoint).await?;
    settings.endpoint.clone_from(&front.endpoint);

    let refused = put(settings).await?;

    assert!(matches!(refused, Err(Error::Storage { is_write: true })));
    assert!(real.objects().await?.is_empty());
    let test = "encrypted::a_real_store_behind_a_certificate_is_reached_only_with_trust";
    assert!(again_trusting(test, &front.endpoint, &front.certificate)?);
    Ok(())
}

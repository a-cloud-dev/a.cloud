use acloud_core::Cloud;
use acloud_core::seals::{Renewal, Seal};
use laravel::config::Config;
use laravel::crypt::{Encrypter, KeyError};

pub async fn renew(cloud: &Cloud, config: &Config) -> laravel::Result<Option<Renewal>> {
    let app = &config.app;
    if app.previous_keys.is_empty() {
        return Ok(None);
    }
    let unusable = |error: KeyError| laravel::Error::new(500, error);
    let current = key_of(config)?;
    let any = Encrypter::from_config(app).map_err(unusable)?;
    let done = cloud
        .renew_seals(|sealed| renewed(&current, &any, sealed))
        .await?;
    if done.unreadable > 0 {
        tracing::warn!(
            unreadable = done.unreadable,
            "some stored secrets open with none of the given keys; add their key to APP_PREVIOUS_KEYS or enter them anew"
        );
    } else {
        tracing::warn!(
            renewed = done.renewed,
            "every stored secret is sealed with APP_KEY; remove APP_PREVIOUS_KEYS and start again"
        );
    }
    Ok(Some(done))
}

pub async fn not_opened_by_the_key(cloud: &Cloud, config: &Config) -> laravel::Result<usize> {
    let current = key_of(config)?;
    let found = cloud
        .renew_seals(|sealed| match current.decrypt_string(sealed) {
            Ok(_) => Seal::Current,
            Err(_) => Seal::Unreadable,
        })
        .await?;
    Ok(found.unreadable)
}

fn key_of(config: &Config) -> laravel::Result<Encrypter> {
    Encrypter::new(
        config.app.key.as_deref().unwrap_or_default(),
        config.app.cipher,
    )
    .map_err(|error| laravel::Error::new(500, error))
}

fn renewed(current: &Encrypter, any: &Encrypter, sealed: &str) -> Seal {
    if current.decrypt_string(sealed).is_ok() {
        return Seal::Current;
    }
    let plain = any.decrypt_string(sealed).ok();
    plain
        .and_then(|plain| current.encrypt_string(&plain).ok())
        .map_or(Seal::Unreadable, Seal::Renewed)
}

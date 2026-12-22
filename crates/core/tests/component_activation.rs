use std::error::Error;

use acloud_core::{
    Cloud,
    plugins::{ComponentArtifact, ComponentBinding, Plugins},
};
use sqlx::PgPool;

type TestResult<T> = Result<T, Box<dyn Error>>;

const CONSUMER: &str = "consumer-component";
const PROVIDER: &str = "provider-component";
const INTERFACE: &str = "vendor:modules/query@0.1.0";
const CONSUMER_DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PROVIDER_DIGEST: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const CONSUMER_BLOB: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const PROVIDER_BLOB: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
const BINDING: ComponentBinding<'static> = ComponentBinding {
    consumer: CONSUMER,
    consumer_digest: CONSUMER_DIGEST,
    provider: PROVIDER,
    provider_digest: PROVIDER_DIGEST,
    interface_id: INTERFACE,
};

async fn setup(db: PgPool) -> TestResult<(Plugins, tempfile::TempDir)> {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db, dir.path())?;
    for (plugin_id, digest, blob_hash, authority) in [
        (CONSUMER, CONSUMER_DIGEST, CONSUMER_BLOB, "authority-c"),
        (PROVIDER, PROVIDER_DIGEST, PROVIDER_BLOB, "authority-p"),
    ] {
        let artifact = ComponentArtifact {
            plugin_id,
            version: "1.0.0",
            digest,
            blob_hash,
            authority,
        };
        assert!(!cloud.plugins.stage_component_artifact(artifact).await?);
        assert!(cloud.plugins.get_plugin(plugin_id).await?.is_none());
        cloud
            .plugins
            .set_component_authority(authority, true)
            .await?;
        assert!(cloud.plugins.stage_component_artifact(artifact).await?);
        assert!(
            !cloud
                .plugins
                .get_plugin(plugin_id)
                .await?
                .ok_or("identity missing")?
                .enabled
        );
        cloud.plugins.set_enabled(plugin_id, true).await?;
    }
    Ok((cloud.plugins, dir))
}

async fn revision(plugins: &Plugins) -> TestResult<i64> {
    Ok(plugins
        .component_activation_revision(CONSUMER)
        .await?
        .ok_or("missing revision")?)
}

async fn activate_approved(plugins: &Plugins) -> TestResult<()> {
    plugins.set_component_approval(BINDING, true).await?;
    assert!(
        plugins
            .activate_component_binding(BINDING, revision(plugins).await?)
            .await?
    );
    Ok(())
}

#[sqlx::test]
async fn exact_approval_and_revision_are_required_for_activation(db: PgPool) -> TestResult<()> {
    let (plugins, dir) = setup(db.clone()).await?;
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    let unapproved = revision(&plugins).await?;
    assert!(
        !plugins
            .activate_component_binding(BINDING, unapproved)
            .await?
    );
    plugins.set_component_approval(BINDING, true).await?;
    assert!(
        !plugins
            .activate_component_binding(BINDING, unapproved)
            .await?
    );
    let observed = revision(&plugins).await?;
    let (left, right) = tokio::join!(
        plugins.activate_component_binding(BINDING, observed),
        plugins.activate_component_binding(BINDING, observed),
    );
    assert_ne!(left?, right?);
    let reloaded = Cloud::with_pool(db, dir.path())?;
    let selected = reloaded
        .plugins
        .active_component_binding(CONSUMER, INTERFACE)
        .await?
        .ok_or("selection missing")?;
    assert_eq!(selected.consumer_digest, CONSUMER_DIGEST);
    assert_eq!(selected.provider_digest, PROVIDER_DIGEST);
    assert_eq!(selected.consumer_blob_hash, CONSUMER_BLOB);
    assert_eq!(selected.provider_blob_hash, PROVIDER_BLOB);
    assert!(
        reloaded
            .plugins
            .active_component_binding(CONSUMER, "vendor:modules/query@0.2.0")
            .await?
            .is_none()
    );
    Ok(())
}

#[sqlx::test]
async fn disable_trust_change_and_approval_revocation_require_reactivation(
    db: PgPool,
) -> TestResult<()> {
    let (plugins, _dir) = setup(db).await?;
    activate_approved(&plugins).await?;
    plugins.set_enabled(PROVIDER, false).await?;
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    plugins.set_enabled(PROVIDER, true).await?;
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    activate_approved(&plugins).await?;
    plugins
        .set_component_authority("authority-p", false)
        .await?;
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    plugins.set_component_authority("authority-p", true).await?;
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    activate_approved(&plugins).await?;
    let old = revision(&plugins).await?;
    let previous = plugins
        .active_component_binding(CONSUMER, INTERFACE)
        .await?
        .ok_or("selection missing before revocation")?;
    plugins.set_component_approval(BINDING, false).await?;
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    plugins.set_component_approval(BINDING, true).await?;
    assert!(!plugins.activate_component_binding(BINDING, old).await?);
    assert!(
        plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await?
            .is_none()
    );
    activate_approved(&plugins).await?;
    let restored = plugins
        .active_component_binding(CONSUMER, INTERFACE)
        .await?
        .ok_or("selection missing after explicit reactivation")?;
    assert_eq!(previous.provider_digest, restored.provider_digest);
    assert_ne!(previous.activation_epoch, restored.activation_epoch);
    Ok(())
}

#[sqlx::test]
async fn active_manifest_is_bound_to_digest_and_epoch(db: PgPool) -> TestResult<()> {
    let (plugins, _dir) = setup(db.clone()).await?;
    activate_approved(&plugins).await?;
    let old = plugins
        .active_component_binding(CONSUMER, INTERFACE)
        .await?
        .ok_or("missing first binding")?;
    let next_digest = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    let next_manifest = serde_json::json!({"contributes": {"component_actions": ["refresh"]}});
    let next = ComponentBinding {
        consumer_digest: next_digest,
        ..BINDING
    };
    assert!(
        plugins
            .stage_component_artifact_with_manifest(
                ComponentArtifact {
                    plugin_id: CONSUMER,
                    version: "2.0.0",
                    digest: next_digest,
                    blob_hash: CONSUMER_BLOB,
                    authority: "authority-c",
                },
                &next_manifest,
                None,
                None,
            )
            .await?
    );
    assert_eq!(
        plugins.active_component_manifest(&old).await?,
        Some(serde_json::json!({}))
    );
    plugins.set_component_approval(next, true).await?;
    assert!(
        plugins
            .activate_component_binding(next, revision(&plugins).await?)
            .await?
    );
    assert_eq!(plugins.active_component_manifest(&old).await?, None);
    let current = plugins
        .active_component_binding(CONSUMER, INTERFACE)
        .await?
        .ok_or("missing upgrade")?;
    assert_eq!(
        plugins.active_component_manifest(&current).await?,
        Some(next_manifest.clone())
    );

    plugins.set_component_approval(next, false).await?;
    plugins.set_component_approval(next, true).await?;
    assert_eq!(plugins.active_component_manifest(&current).await?, None);
    assert!(
        plugins
            .activate_component_binding(next, revision(&plugins).await?)
            .await?
    );
    let reactivated = plugins
        .active_component_binding(CONSUMER, INTERFACE)
        .await?
        .ok_or("missing reactivation")?;
    assert_eq!(plugins.active_component_manifest(&current).await?, None);
    assert_eq!(
        plugins.active_component_manifest(&reactivated).await?,
        Some(next_manifest)
    );
    Ok(())
}

use acloud_apps::registry_token::{TokenMark, sealed_token, set_token, token_marks};
use acloud_apps::{ComponentError, PluginRegistry};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::holds::audit_details;
use sqlx::PgPool;

use crate::samples::source;
use crate::support::TestResult;

async fn add(cloud: &Cloud, source: &PluginRegistry) -> Result<PluginRegistry, ComponentError> {
    committed(cloud, async |tx| {
        acloud_apps::registries::add(tx, source, &By::System("test")).await
    })
    .await
}

async fn mark(cloud: &Cloud) -> Result<Option<TokenMark>, Box<dyn std::error::Error>> {
    let marks = token_marks(&mut *cloud.connection().await?).await?;
    Ok(marks.get(&source().id).cloned())
}

#[sqlx::test]
async fn a_token_moves_with_the_path_and_not_to_another_host_port_or_scheme(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    let first = source();
    let by = By::System("test");
    let mut here = add(&cloud, &first).await?;
    for (url, stays) in [
        ("https://plugins.example.test/apps/index.json", true),
        ("https://plugins.example.test:8443/index.json", false),
        ("http://plugins.example.test:8443/index.json", false),
        ("https://moved.example/index.json", false),
    ] {
        committed(&cloud, async |tx| {
            set_token(tx, (&here.id, &here.url), "sealed", &by).await
        })
        .await?;
        let next = PluginRegistry {
            url: url.to_owned(),
            ..first.clone()
        };

        let planned = (here.id.as_str(), next.url.as_str());
        let early = sealed_token(&mut *cloud.connection().await?, planned).await?;
        assert_eq!(early, None, "{url} is not the kept address yet");

        here = add(&cloud, &next).await?;

        assert_eq!(mark(&cloud).await?.is_some(), stays, "{url}");
        let at = (here.id.as_str(), here.url.as_str());
        let sealed = sealed_token(&mut *cloud.connection().await?, at).await?;
        assert_eq!(sealed.is_some(), stays, "{url}");
    }
    let removed = audit_details(&db, "admin.registry.token_remove").await?;
    assert_eq!(removed.len(), 3);
    Ok(())
}

#[sqlx::test]
async fn a_token_for_an_address_that_moved_meanwhile_is_not_kept(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db, dir.path())?;
    let before = add(&cloud, &source()).await?;
    let moved = PluginRegistry {
        url: "https://moved.example/index.json".to_owned(),
        ..source()
    };
    add(&cloud, &moved).await?;

    let kept = committed(&cloud, async |tx| {
        let at = (before.id.as_str(), before.url.as_str());
        set_token(tx, at, "sealed", &By::System("test")).await
    })
    .await;

    assert!(matches!(kept, Err(acloud_base::Error::NotFound)));
    assert_eq!(mark(&cloud).await?, None);
    Ok(())
}

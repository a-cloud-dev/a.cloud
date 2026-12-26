use acloud_apps::{INSTALLED_ARTWORK, PluginArtwork, PluginRegistry};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::json;
use sqlx::PgPool;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn registry(key: &str) -> PluginRegistry {
    PluginRegistry {
        id: "fixtures".to_owned(),
        name: "Fixtures".to_owned(),
        url: "https://plugins.example.test/index.json".to_owned(),
        public_key_ed25519: key.to_owned(),
        enabled: true,
        etag: String::new(),
        cached_index_json: json!({}),
        synced_at: None,
        sync_error: String::new(),
    }
}

#[sqlx::test]
async fn a_registry_needs_a_key_to_be_added_and_to_be_synced(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    for key in ["", "abc", &"g".repeat(64)] {
        assert!(
            committed(&cloud, async |tx| acloud_apps::registries::upsert(
                tx,
                &registry(key),
                &By::System("test")
            )
            .await)
            .await
            .is_err()
        );
    }
    let added = committed(&cloud, async |tx| {
        acloud_apps::registries::upsert(tx, &registry(&"a".repeat(64)), &By::System("test")).await
    })
    .await?;
    assert!(!added.needs_key());
    sqlx::query("UPDATE plugin_registries SET public_key_ed25519 = '' WHERE id = 'fixtures'")
        .execute(&db)
        .await?;
    let synced = committed(&cloud, async |tx| {
        acloud_apps::registries::keep_index(tx, "fixtures", "etag", &json!({}), &By::System("test"))
            .await
    })
    .await;
    assert!(synced.is_err());
    let listed = acloud_apps::registries::list(&mut *cloud.connection().await?).await?;
    assert!(
        listed
            .iter()
            .any(|row| row.id == "fixtures" && row.needs_key())
    );
    Ok(())
}

#[sqlx::test]
async fn artwork_is_released_with_its_entry_its_registry_and_its_plugin(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    let file = PluginArtwork {
        app: "notes".to_owned(),
        path: "assets/icon.png".to_owned(),
        sha256: "1".repeat(64),
        blob_hash: "2".repeat(64),
        media_type: "image/png".to_owned(),
        size: 7,
    };
    let owner = "registry:fixtures";
    committed(&cloud, async |tx| {
        acloud_apps::registries::upsert(tx, &registry(&"a".repeat(64)), &By::System("test")).await
    })
    .await?;
    committed(&cloud, async |tx| {
        acloud_apps::artwork::replace(tx, owner, std::slice::from_ref(&file), &By::System("test"))
            .await
    })
    .await?;
    assert_eq!(
        acloud_apps::artwork::find(&mut *cloud.connection().await?, &file.sha256).await?,
        Some(file.clone())
    );
    committed(&cloud, async |tx| {
        acloud_apps::artwork::replace(tx, owner, &[], &By::System("test")).await
    })
    .await?;
    assert_eq!(
        acloud_apps::artwork::find(&mut *cloud.connection().await?, &file.sha256).await?,
        None
    );
    let dead: i64 = sqlx::query_scalar("SELECT count(*) FROM dead_blobs WHERE blob = $1")
        .bind(&file.blob_hash)
        .fetch_one(&db)
        .await?;
    assert_eq!(dead, 1);

    committed(&cloud, async |tx| {
        acloud_apps::artwork::replace(tx, owner, std::slice::from_ref(&file), &By::System("test"))
            .await
    })
    .await?;
    committed(&cloud, async |tx| {
        acloud_apps::artwork::replace(
            tx,
            INSTALLED_ARTWORK,
            std::slice::from_ref(&file),
            &By::System("test"),
        )
        .await
    })
    .await?;
    sqlx::query("DELETE FROM plugin_registries WHERE id = 'fixtures'")
        .execute(&db)
        .await?;
    assert_eq!(
        acloud_apps::artwork::list(&mut *cloud.connection().await?, owner).await?,
        []
    );
    assert_eq!(
        acloud_apps::artwork::list(&mut *cloud.connection().await?, INSTALLED_ARTWORK)
            .await?
            .len(),
        1
    );
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, enabled, status,
                              installed_at, updated_at)
         VALUES ('notes', '1.0.0', 'builtin', '{}', true, 'active', 1, 1)",
    )
    .execute(&db)
    .await?;
    sqlx::query("DELETE FROM plugins WHERE id = 'notes'")
        .execute(&db)
        .await?;
    assert_eq!(
        acloud_apps::artwork::list(&mut *cloud.connection().await?, INSTALLED_ARTWORK).await?,
        []
    );
    Ok(())
}

#[sqlx::test]
async fn a_changed_address_or_key_forgets_what_was_cached(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db, dir.path())?;
    for changed in [
        PluginRegistry {
            url: "https://other.example/index.json".to_owned(),
            ..registry(&"a".repeat(64))
        },
        registry(&"b".repeat(64)),
    ] {
        let first = registry(&"a".repeat(64));
        committed(&cloud, async |tx| {
            acloud_apps::registries::upsert(tx, &first, &By::System("test")).await
        })
        .await?;
        let cached = serde_json::json!({ "packages": [] });
        committed(&cloud, async |tx| {
            acloud_apps::registries::keep_index(
                tx,
                &first.id,
                "\"1\"",
                &cached,
                &By::System("test"),
            )
            .await
        })
        .await?;
        let kept = committed(&cloud, async |tx| {
            acloud_apps::registries::upsert(tx, &first, &By::System("test")).await
        })
        .await?;
        assert_eq!(
            (kept.etag.as_str(), &kept.cached_index_json),
            ("\"1\"", &cached)
        );
        let moved = committed(&cloud, async |tx| {
            acloud_apps::registries::upsert(tx, &changed, &By::System("test")).await
        })
        .await?;
        assert_eq!(moved.etag, "");
        assert_eq!(moved.cached_index_json, serde_json::json!({}));
        assert_eq!(moved.synced_at, None);
    }
    Ok(())
}

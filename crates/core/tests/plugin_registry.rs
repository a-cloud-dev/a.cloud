use acloud_apps::registries::{ReadIndex, keep_index};
use acloud_apps::registry_token::{TokenMark, sealed_token, set_token, token_marks};
use acloud_apps::{ComponentError, INSTALLED_ARTWORK, PluginArtwork, PluginRegistry};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::holds::audit_details;
use serde_json::{Value, json};
use sqlx::PgPool;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn read<'a>(etag: &'a str, content: &'a Value) -> ReadIndex<'a> {
    ReadIndex {
        etag,
        content,
        made_at: None,
        withdrawn: &[],
    }
}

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
            committed(&cloud, async |tx| acloud_apps::registries::add(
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
        acloud_apps::registries::add(tx, &registry(&"a".repeat(64)), &By::System("test")).await
    })
    .await?;
    assert!(!added.needs_key());
    sqlx::query("UPDATE plugin_registries SET public_key_ed25519 = '' WHERE id = 'fixtures'")
        .execute(&db)
        .await?;
    let synced = committed(&cloud, async |tx| {
        keep_index(tx, &added, &read("etag", &json!({})), &By::System("test")).await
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
        acloud_apps::registries::add(tx, &registry(&"a".repeat(64)), &By::System("test")).await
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
async fn a_second_source_with_the_id_of_the_first_is_refused(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db, dir.path())?;
    let first = registry(&"a".repeat(64));
    let second = PluginRegistry {
        url: "https://other.example/index.json".to_owned(),
        ..registry(&"b".repeat(64))
    };
    let add = async |source: &PluginRegistry| {
        committed(&cloud, async |tx| {
            acloud_apps::registries::add(tx, source, &By::System("test")).await
        })
        .await
    };
    add(&first).await?;

    let refused = add(&second).await;

    assert!(matches!(refused, Err(acloud_base::Error::AlreadyExists(_))));
    let kept = acloud_apps::registries::list(&mut *cloud.connection().await?).await?;
    let same = kept.iter().find(|row| row.id == first.id);
    assert_eq!(same, Some(&first));
    Ok(())
}

const NEW_ADDRESS: &str = "https://moved.example/index.json";

fn moved() -> PluginRegistry {
    PluginRegistry {
        name: "FIXTURES".to_owned(),
        url: NEW_ADDRESS.to_owned(),
        ..registry(&"a".repeat(64))
    }
}

async fn add(cloud: &Cloud, source: &PluginRegistry) -> acloud_base::Result<PluginRegistry> {
    committed(cloud, async |tx| {
        acloud_apps::registries::add(tx, source, &By::System("test")).await
    })
    .await
}

async fn kept(cloud: &Cloud) -> Result<PluginRegistry, Box<dyn std::error::Error>> {
    let all = acloud_apps::registries::list(&mut *cloud.connection().await?).await?;
    let found = all.into_iter().find(|row| row.id == "fixtures");
    Ok(found.ok_or("the source is gone")?)
}

#[sqlx::test]
async fn a_source_with_the_same_key_moves_and_forgets_what_the_old_address_said(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    let first = PluginRegistry {
        url: "https://name:hidden@plugins.example.test/index.json?token=hidden".to_owned(),
        ..registry(&"a".repeat(64))
    };
    add(&cloud, &first).await?;
    sqlx::query(
        "UPDATE plugin_registries SET enabled = false, etag = 'old', synced_at = 1, \
         sync_error = 'old', cached_index_json = '{\"packages\": []}' WHERE id = 'fixtures'",
    )
    .execute(&db)
    .await?;

    let answered = add(&cloud, &moved()).await?;

    let expected = PluginRegistry {
        url: NEW_ADDRESS.to_owned(),
        enabled: false,
        ..first
    };
    assert_eq!(answered, expected);
    assert_eq!(kept(&cloud).await?, expected);
    let written = audit_details(&db, "admin.registry.move").await?;
    let [only] = written.as_slice() else {
        return Err(format!("one entry, not {written:?}").into());
    };
    let said: serde_json::Value = serde_json::from_str(only)?;
    assert_eq!(
        said,
        json!({ "from": "https://plugins.example.test/index.json", "to": NEW_ADDRESS })
    );
    Ok(())
}

#[sqlx::test]
async fn a_source_that_is_added_again_unchanged_is_refused_and_not_recorded(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    let first = registry(&"a".repeat(64));
    add(&cloud, &first).await?;

    let refused = add(&cloud, &first).await;

    assert!(matches!(refused, Err(acloud_base::Error::AlreadyExists(_))));
    assert!(audit_details(&db, "admin.registry.move").await?.is_empty());
    Ok(())
}

#[sqlx::test]
async fn what_the_old_address_answers_after_the_move_is_not_kept(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db, dir.path())?;
    let before = add(&cloud, &registry(&"a".repeat(64))).await?;
    add(&cloud, &moved()).await?;

    let late = committed(&cloud, async |tx| {
        let old = json!({ "packages": ["old"] });
        keep_index(tx, &before, &read("old", &old), &By::System("test")).await
    })
    .await;
    committed(&cloud, async |tx| {
        acloud_apps::registries::record_sync(tx, &before, "old", &By::System("test")).await
    })
    .await?;

    assert!(matches!(
        late,
        Err(ComponentError::Core(acloud_base::Error::NotFound))
    ));
    let now = kept(&cloud).await?;
    assert_eq!((now.etag.as_str(), now.sync_error.as_str()), ("", ""));
    assert_eq!(now.cached_index_json, json!({}));
    Ok(())
}

#[sqlx::test]
async fn two_moves_at_once_leave_one_address_and_a_true_trail(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    let first = registry(&"a".repeat(64));
    add(&cloud, &first).await?;
    let one = moved();
    let other = PluginRegistry {
        url: "https://other.example/index.json".to_owned(),
        ..moved()
    };
    let stranger = PluginRegistry {
        url: "https://stranger.example/index.json".to_owned(),
        ..registry(&"b".repeat(64))
    };

    let (one, two, three) = tokio::join!(
        add(&cloud, &one),
        add(&cloud, &other),
        add(&cloud, &stranger)
    );

    one?;
    two?;
    assert!(matches!(three, Err(acloud_base::Error::AlreadyExists(_))));
    let written = audit_details(&db, "admin.registry.move").await?;
    let steps = written
        .iter()
        .map(|entry| serde_json::from_str::<serde_json::Value>(entry))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["from"], first.url.as_str());
    assert_eq!(steps[1]["from"], steps[0]["to"]);
    assert_eq!(steps[1]["to"], kept(&cloud).await?.url.as_str());
    Ok(())
}

#[sqlx::test]
async fn a_new_cloud_trusts_its_own_store(db: PgPool) -> TestResult {
    let own: String = sqlx::query_scalar(
        "SELECT public_key_ed25519 FROM plugin_registries WHERE id = 'official'",
    )
    .fetch_one(&db)
    .await?;
    let mut c = db.acquire().await?;
    assert_eq!(acloud_apps::trusted(&mut c).await?, [own]);
    Ok(())
}

async fn mark(cloud: &Cloud) -> Result<Option<TokenMark>, Box<dyn std::error::Error>> {
    let marks = token_marks(&mut *cloud.connection().await?).await?;
    Ok(marks.get("fixtures").cloned())
}

#[sqlx::test]
async fn a_token_moves_with_the_path_and_not_to_another_host_port_or_scheme(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    let first = registry(&"a".repeat(64));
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
    let before = add(&cloud, &registry(&"a".repeat(64))).await?;
    add(&cloud, &moved()).await?;

    let kept = committed(&cloud, async |tx| {
        let at = (before.id.as_str(), before.url.as_str());
        set_token(tx, at, "sealed", &By::System("test")).await
    })
    .await;

    assert!(matches!(kept, Err(acloud_base::Error::NotFound)));
    assert_eq!(mark(&cloud).await?, None);
    Ok(())
}

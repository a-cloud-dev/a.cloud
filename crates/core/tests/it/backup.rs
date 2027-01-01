use acloud_base::Error;
use acloud_core::backup::{AppKey, Manifest};
use acloud_core::confirmations::Unconfirmed;
use acloud_core::testing::rewrites;
use acloud_core::{Cloud, CloudConfig};
use acloud_files::Permissions;
use acloud_files::shares::Grantee;
use acloud_store::TableEntry;
use sqlx::{PgPool, Row};

use crate::common::*;

pub const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-backup-tests",
    from_environment: true,
};

pub async fn empty_instance() -> (Cloud, tempfile::TempDir) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let database_url = acloud_core::testing::empty_database(&url).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cloud = Cloud::open(&CloudConfig {
        database_url,
        data: dir.path().to_path_buf(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .unwrap();
    (cloud, dir)
}

async fn rows_of(db: &PgPool, table: &str) -> String {
    let sql = format!(
        "SELECT COALESCE(string_agg(j, E'\\n' ORDER BY j), '') FROM (SELECT row_to_json(t)::text AS j FROM \"{table}\" t) x"
    );
    sqlx::query(&sql).fetch_one(db).await.unwrap().get(0)
}

async fn populate(w: &World) -> i64 {
    let ann = user(w, "ann").await;
    let bob = user(w, "bob").await;
    let docs = populate_files(w, ann).await;
    share_with(w, ann, docs, bob, Permissions::EDITOR).await;
    w.cloud
        .shares()
        .create(ann, docs, Grantee::Link, terms(Permissions::READ))
        .await
        .unwrap();
    let staff = acloud_core::testing::groups::create(&w.cloud, "staff")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&w.cloud, staff, &[bob])
        .await
        .unwrap();
    let team = w.cloud.teams.create("Archive", Some(10_000)).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::EDITOR)
        .await
        .unwrap();
    file(w, bob, team.node_id, "shared.txt", "team content").await;
    ann
}

async fn populate_files(w: &World, ann: i64) -> i64 {
    let root = root_id(w, ann).await;
    let docs = dir(w, ann, root, "docs").await.node.id;
    let note = file(w, ann, docs, "note.txt", "first draft").await.node.id;
    file(w, ann, docs, "note.txt", "second draft").await;
    file(w, ann, docs, "empty.txt", "").await;
    file(w, ann, root, "ünï cödé.bin", "binary \u{0} bytes").await;
    let gone = file(w, ann, docs, "gone.txt", "to the trash").await.node.id;
    w.cloud.files().trash(ann, gone).await.unwrap();
    w.cloud.files().set_starred(ann, note, true).await.unwrap();
    docs
}

async fn same_bytes(left: &Cloud, right: &Cloud, hash: &str) {
    let read = async |cloud: &Cloud| {
        let path = cloud.blobs.local(hash).await.unwrap();
        std::fs::read(path).unwrap()
    };
    let (a, b) = (read(left).await, read(right).await);
    assert_eq!(blake3::hash(&b).to_hex().as_str(), hash);
    assert_eq!(a, b);
}

#[sqlx::test]
async fn a_restore_into_an_empty_instance_gives_back_every_row_and_every_file(db: PgPool) {
    let w = world(db);
    let ann = populate(&w).await;
    sqlx::query(
        "INSERT INTO upload_reservations (user_id, upload, bytes, renewed_at) VALUES ($1, 'u', 9, 0)",
    )
    .bind(ann)
    .execute(&w.db)
    .await
    .unwrap();
    rewrites::finished(&w.db, ann, 9, 0).await.unwrap();
    let asked = Unconfirmed {
        tool: "move".to_owned(),
        app: "files".to_owned(),
        arguments: serde_json::json!({}),
    };
    w.cloud.confirmations.keep(ann, &asked).await.unwrap();
    let backup = tempfile::tempdir().unwrap();

    let manifest = w.cloud.backups.create(backup.path(), KEY).await.unwrap();
    let (other, _data) = empty_instance().await;
    let restored = other.backups.restore(backup.path(), KEY).await.unwrap();

    assert_eq!(restored.tables, manifest.tables.len());
    assert_eq!(restored.blobs, manifest.blob_count);
    for table in &manifest.tables {
        assert_eq!(
            rows_of(&w.db, &table.name).await,
            rows_of(&other.db, &table.name).await,
            "table {}",
            table.name
        );
    }
    assert_eq!(rows_of(&other.db, "upload_reservations").await, "");
    assert_eq!(rows_of(&other.db, "plugin_rewrites").await, "");
    assert!(
        manifest
            .tables
            .iter()
            .all(|table| table.name != "plugin_rights_pending")
    );
    assert_eq!(rows_of(&other.db, "assistant_confirmations").await, "");
    let hashes: Vec<String> = sqlx::query_scalar(
        "SELECT blob FROM nodes WHERE blob IS NOT NULL UNION SELECT blob FROM versions",
    )
    .fetch_all(&w.db)
    .await
    .unwrap();
    assert!(hashes.len() >= 4);
    for hash in &hashes {
        same_bytes(&w.cloud, &other, hash).await;
    }
    let root = other.files().root(ann).await.unwrap();
    assert_eq!(
        other
            .files()
            .children(ann, root.node.id)
            .await
            .unwrap()
            .len(),
        2
    );
    let fresh = other
        .files()
        .create_dir(ann, root.node.id, "after")
        .await
        .unwrap();
    assert!(fresh.node.id > root.node.id);
    assert_eq!(
        other.files().usage(ann).await.unwrap(),
        w.cloud.files().usage(ann).await.unwrap()
    );
}

#[sqlx::test]
async fn a_restore_refuses_an_instance_that_already_has_data(db: PgPool) {
    let w = world(db);
    populate(&w).await;
    let backup = tempfile::tempdir().unwrap();
    w.cloud.backups.create(backup.path(), KEY).await.unwrap();

    assert!(matches!(
        w.cloud.backups.restore(backup.path(), KEY).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud.backups.create(backup.path(), KEY).await,
        Err(Error::Invalid { .. })
    ));
}

#[sqlx::test]
async fn a_damaged_backup_is_refused_before_anything_is_kept(db: PgPool) {
    let w = world(db);
    populate(&w).await;
    let backup = tempfile::tempdir().unwrap();
    w.cloud.backups.create(backup.path(), KEY).await.unwrap();
    let nodes = backup.path().join("tables").join("nodes.copy");
    let mut bytes = std::fs::read(&nodes).unwrap();
    let last = bytes.len() - 5;
    bytes[last] ^= 0xff;
    std::fs::write(&nodes, bytes).unwrap();
    let (other, _data) = empty_instance().await;

    assert!(other.backups.restore(backup.path(), KEY).await.is_err());

    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&other.db)
        .await
        .unwrap();
    assert_eq!(users, 0);
}

fn add_table(backup: &std::path::Path, name: &str, is_of_an_app: bool) {
    let file = backup.join("manifest.json");
    let mut manifest: Manifest = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let empty = manifest
        .tables
        .iter()
        .find(|table| table.rows == 0)
        .unwrap();
    let tables = backup.join("tables");
    let copy = tables.join(format!("{name}.copy"));
    std::fs::copy(tables.join(format!("{}.copy", empty.name)), copy).unwrap();
    let added = TableEntry {
        name: name.to_owned(),
        ..empty.clone()
    };
    if is_of_an_app {
        manifest.plugin_tables.push(added);
    } else {
        manifest.tables.push(added);
    }
    std::fs::write(&file, serde_json::to_vec(&manifest).unwrap()).unwrap();
}

#[sqlx::test]
async fn a_backup_that_names_a_table_it_may_not_write_is_refused_before_anything_is_kept(
    db: PgPool,
) {
    let w = world(db);
    populate(&w).await;
    for (name, is_of_an_app) in [
        ("plugin_rights_nodes", false),
        ("users\" (id) FROM STDIN; --", false),
        ("public.plugin_rights_nodes", true),
        ("pg_catalog.pg_authid", true),
    ] {
        let backup = tempfile::tempdir().unwrap();
        w.cloud.backups.create(backup.path(), KEY).await.unwrap();
        add_table(backup.path(), name, is_of_an_app);
        let (other, _data) = empty_instance().await;

        let refused = other.backups.restore(backup.path(), KEY).await;

        assert!(
            matches!(refused, Err(Error::Invalid { .. })),
            "{name}: {refused:?}"
        );
        assert_eq!(other.users.count().await.unwrap(), 0, "{name}");
    }
}

#[sqlx::test]
async fn a_backup_taken_while_files_are_written_is_one_consistent_snapshot(db: PgPool) {
    let w = world(db);
    let ann = populate(&w).await;
    let root = root_id(&w, ann).await;
    let writer = {
        let cloud = w.cloud.clone();
        tokio::spawn(async move {
            for index in 0..40 {
                let body = format!("written while backing up {index}");
                let stream =
                    futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(body))]);
                let Ok((blob, ())) = cloud.blobs.store(stream, None, ()).await else {
                    return;
                };
                let put =
                    acloud_core::testing::filing::Put::new(root, format!("live-{index}.txt"), blob);
                let _ = cloud.files().put(ann, put).await;
            }
        })
    };
    let backup = tempfile::tempdir().unwrap();
    w.cloud.backups.create(backup.path(), KEY).await.unwrap();
    writer.await.unwrap();
    let (other, _data) = empty_instance().await;

    other.backups.restore(backup.path(), KEY).await.unwrap();

    let mismatched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users u LEFT JOIN file_counts f ON f.owner_id = u.id \
         WHERE COALESCE(f.nodes, 0) <> (SELECT count(*) FROM nodes n WHERE n.owner_id = u.id)",
    )
    .fetch_one(&other.db)
    .await
    .unwrap();
    assert_eq!(mismatched, 0);
    let hashes: Vec<String> = sqlx::query_scalar("SELECT blob FROM nodes WHERE blob IS NOT NULL")
        .fetch_all(&other.db)
        .await
        .unwrap();
    for hash in &hashes {
        let path = other.blobs.local(hash).await.unwrap();
        assert!(path.exists(), "{hash}");
        assert_eq!(
            blake3::hash(&std::fs::read(path).unwrap())
                .to_hex()
                .as_str(),
            hash
        );
    }
}

#[sqlx::test]
async fn a_running_backup_holds_the_blob_sweep_off_so_nothing_vanishes_under_it(db: PgPool) {
    let w = world(db);
    let blobs = &w.cloud.blobs;
    let lonely = blobs
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(
                "deleted meanwhile",
            ))]),
            None,
            (),
        )
        .await
        .unwrap()
        .0;
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&w.db)
        .await
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(blobs.local(&lonely.hash).await.unwrap())
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200))
        .unwrap();

    let hold = w.cloud.backups.hold_sweep().await.unwrap();
    assert_eq!(w.cloud.blobs.sweep().await.unwrap(), 0);
    assert!(blobs.local(&lonely.hash).await.is_ok());
    drop(hold);

    let mut removed = 0;
    for _ in 0..200 {
        removed = w.cloud.blobs.sweep().await.unwrap();
        if removed == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(removed, 1);
    assert!(blobs.local(&lonely.hash).await.is_err());
}

#[sqlx::test]
async fn the_key_travels_in_its_own_private_file_and_a_mismatching_key_is_refused(db: PgPool) {
    let w = world(db);
    populate(&w).await;
    let backup = tempfile::tempdir().unwrap();
    let own = AppKey {
        value: "base64:key-in-the-data-dir",
        from_environment: false,
    };

    let manifest = w.cloud.backups.create(backup.path(), own).await.unwrap();

    assert!(manifest.key_included);
    assert_eq!(
        std::fs::read_to_string(backup.path().join("app.key")).unwrap(),
        "base64:key-in-the-data-dir"
    );
    let (other, data) = empty_instance().await;
    let wrong = AppKey {
        value: "base64:another",
        from_environment: true,
    };
    assert!(other.backups.restore(backup.path(), wrong).await.is_err());
    other.backups.restore(backup.path(), own).await.unwrap();
    let mode = std::fs::metadata(data.path().join("app.key")).unwrap();
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&mode.permissions()) & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::read_to_string(data.path().join("app.key")).unwrap(),
        "base64:key-in-the-data-dir"
    );
}

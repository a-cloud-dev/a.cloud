use acloud_core::testing::aging::newest_migration;
use acloud_core::testing::create_database;
use acloud_core::{Cloud, CloudConfig};
use sqlx::migrate::Migrator;
use sqlx::{Connection, PgConnection};

const LAST_OF_0_6: i64 = 1060;

async fn open(database_url: &str) -> Result<Cloud, acloud_base::Error> {
    let data = tempfile::tempdir().unwrap();
    Cloud::open(&CloudConfig {
        database_url: database_url.to_owned(),
        data: data.path().to_path_buf(),
        max_connections: 2,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_deletes_what_people_made_in_old_apps_only_when_told_to() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let url = &made.url;
    let mut database = PgConnection::connect(url).await.unwrap();
    let migrations = sqlx::migrate!()
        .iter()
        .filter(|one| one.version <= LAST_OF_0_6)
        .cloned()
        .collect();
    Migrator {
        migrations,
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::raw_sql(
        "INSERT INTO users (username, display_name, password, created_at)
             VALUES ('ann', 'Ann', 'x', 0);
         INSERT INTO dav_collections (owner_id, kind, uri, display_name, is_default, created_at)
             SELECT id, 'addressbook', 'contacts', 'Contacts', TRUE, 0 FROM users;
         INSERT INTO dav_objects
             (collection_id, uri, uid, etag, data, size, component, created_at, modified_at)
             SELECT id, 'bob.vcf', 'bob', 'e', 'x', 1, 'VCARD', 0, 0 FROM dav_collections;
         INSERT INTO mail_domains (name, created_at) VALUES ('example.org', 0);",
    )
    .execute(&mut database)
    .await
    .unwrap();

    let refused = open(url).await.err().unwrap().to_string();

    for part in [
        "calendars and contacts, mail for good",
        "backup",
        "ACLOUD_DELETE_OLD_APP_DATA=yes",
    ] {
        assert!(refused.contains(part), "{refused}");
    }
    assert_eq!(newest_migration(url).await.unwrap(), LAST_OF_0_6);

    sqlx::raw_sql("DELETE FROM dav_objects; DELETE FROM mail_domains;")
        .execute(&mut database)
        .await
        .unwrap();
    open(url).await.unwrap();
    assert!(newest_migration(url).await.unwrap() > LAST_OF_0_6);
}

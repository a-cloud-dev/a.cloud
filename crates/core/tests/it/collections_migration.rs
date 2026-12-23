use sqlx::PgPool;
use sqlx::migrate::Migrator;

const PORT: i64 = 1080;

async fn migrate_before(db: &PgPool, version: i64) {
    let all = sqlx::migrate!();
    let earlier = all
        .migrations
        .iter()
        .filter(|one| one.version < version)
        .cloned()
        .collect();
    let migrator = Migrator {
        migrations: earlier,
        ..Migrator::DEFAULT
    };
    migrator.run(db).await.unwrap();
}

async fn stored(db: &PgPool, collection: i64, uri: &str, data: &str) {
    sqlx::query(
        "INSERT INTO dav_objects (collection_id, uri, uid, etag, data, size, component, \
         search_text, created_at, modified_at) VALUES ($1, $2, $2, 'e', $3, 1, 'VCARD', '', 0, 0)",
    )
    .bind(collection)
    .bind(uri)
    .bind(data)
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn contacts_from_before_get_their_whole_name_and_their_groups(db: PgPool) {
    migrate_before(&db, PORT).await;
    let owner: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at) \
         VALUES ('ada', 'Ada', 'x', 0) RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let book: i64 = sqlx::query_scalar(
        "INSERT INTO dav_collections (owner_id, kind, uri, display_name, created_at) \
         VALUES ($1, 'addressbook', 'contacts', 'Contacts', 0) RETURNING id",
    )
    .bind(owner)
    .fetch_one(&db)
    .await
    .unwrap();
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Ada Augusta\r\n  King\\, Countess of Love\r\n\tlace \\\\ Byron\r\nCATEGORIES:Family,Work\\, abroad\r\nitem1.CATEGORIES: Friends ,Fam\r\n ily\r\nEND:VCARD\r\n";
    stored(&db, book, "ada", card).await;
    stored(
        &db,
        book,
        "bare",
        "BEGIN:VCARD\r\nVERSION:3.0\r\nEND:VCARD\r\n",
    )
    .await;

    sqlx::migrate!().run(&db).await.unwrap();

    let found: Vec<(String, Vec<String>)> =
        sqlx::query_as("SELECT title, categories FROM dav_objects ORDER BY uri")
            .fetch_all(&db)
            .await
            .unwrap();
    let ada = (
        "Ada Augusta King, Countess of Lovelace \\ Byron".to_owned(),
        ["Family", "Friends", "Work, abroad"]
            .map(str::to_owned)
            .into(),
    );
    assert_eq!(found, [ada, (String::new(), Vec::new())]);
}

use std::borrow::Cow;

use acloud_apps::{ComponentError, Trust, trust};
use acloud_core::iam::{By, Client};
use acloud_core::testing::{committed, create_database};
use acloud_core::{Cloud, CloudConfig};
use acloud_people::managers::{Ability, ManagerKey, NewKey, make_key, open_key};
use sqlx::migrate::Migrator;
use sqlx::{Connection, PgConnection};

const NEWEST_BEFORE_APPS_BELONG_TO_A_FILE: i64 = 1530;
const DISTRUSTED: &str = "11aa";
const TRUSTED: &str = "22bb";

async fn earlier(url: &str) {
    let mut database = PgConnection::connect(url).await.unwrap();
    let all = sqlx::migrate!();
    let known = all
        .iter()
        .filter(|one| one.version <= NEWEST_BEFORE_APPS_BELONG_TO_A_FILE);
    Migrator {
        migrations: Cow::Owned(known.cloned().collect()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, display_name, password, is_admin, created_at)
         OVERRIDING SYSTEM VALUE VALUES (1, 'ada', 'Ada', '', TRUE, 0)",
    )
    .execute(&mut database)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO plugin_component_authorities (id, trusted) VALUES ($1, FALSE), ($2, TRUE)",
    )
    .bind(DISTRUSTED)
    .bind(TRUSTED)
    .execute(&mut database)
    .await
    .unwrap();
}

async fn key(cloud: &Cloud) -> ManagerKey {
    let new = NewKey {
        manager: "terraform-prod".to_owned(),
        name: "ci".to_owned(),
        abilities: Ability::ALL.into_iter().collect(),
        networks: Vec::new(),
        apps: Vec::new(),
        takes_over: true,
        days: 30,
    };
    let ada = cloud.by(1);
    let made = committed(cloud, async |tx| make_key(tx, &new, &ada).await).await;
    let (_, secret) = made.unwrap();
    let opened = committed(cloud, async |tx| open_key(tx, &secret, "192.0.2.7").await).await;
    opened.unwrap().on("office").unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_distrust_made_before_the_update_is_lifted_only_by_a_person() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    earlier(&made.url).await;
    let dir = tempfile::tempdir().unwrap();
    let cloud = Cloud::open(&CloudConfig {
        database_url: made.url.clone(),
        data: dir.path().to_path_buf(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .unwrap();
    let key = key(&cloud).await;
    let manager = By::Manager(&cloud.iam, key, Client::default());
    let trusted = async |authority: &str, by: &By<'_>| {
        committed(&cloud, async |tx| {
            trust(tx, Trust::Authority(authority), true, by).await
        })
        .await
    };

    let refused = trusted(DISTRUSTED, &manager).await;

    assert!(
        matches!(refused, Err(ComponentError::Distrusted { .. })),
        "{refused:?}"
    );
    trusted(TRUSTED, &manager).await.unwrap();
    trusted(DISTRUSTED, &cloud.by(1)).await.unwrap();
    trusted(DISTRUSTED, &manager).await.unwrap();
}

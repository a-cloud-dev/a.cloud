use std::sync::Arc;

use acloud_core::testing::plugin_store::drop_roles;
use acloud_store::{Error, Limits, Migration, Mode, Plan, Stores};
use sqlx::{Connection, PgConnection, PgPool};

use crate::memory::{PlainVault, roles_of};

const APPS: usize = 12;

async fn installed(db: &PgPool) -> Vec<String> {
    let apps: Vec<String> = (0..APPS).map(|number| format!("app{number}")).collect();
    for statement in [
        "INSERT INTO plugins (id, version, runtime, manifest_json, enabled, status,
         installed_at, updated_at)
         SELECT id, '1', 'component', '{}', false, 'disabled', 0, 0 FROM unnest($1) id",
        "INSERT INTO plugin_component_authorities (id, trusted)
         SELECT 'a', true WHERE $1::text[] IS NOT NULL",
        "INSERT INTO plugin_component_publishers (plugin_id, authority)
         SELECT id, 'a' FROM unnest($1) id",
    ] {
        sqlx::query(statement)
            .bind(&apps)
            .execute(db)
            .await
            .unwrap();
    }
    apps
}

async fn first_use(stores: Stores, app: String) -> Result<(), Error> {
    let tables = [Migration {
        number: 1,
        name: "notes".into(),
        statements: "CREATE TABLE notes (tenant text NOT NULL, title text NOT NULL)".into(),
    }];
    stores.migrate(&app, &Plan::new(&tables, None)?).await?;
    let mut session = stores.session(&app, "main", Mode::Write);
    session.begin().await?;
    session
        .query("INSERT INTO notes (title) VALUES ('kept')", &[])
        .await?;
    session.commit().await
}

#[tokio::test(flavor = "multi_thread")]
async fn apps_installed_at_the_same_moment_all_get_their_store() {
    let instance = crate::server_login::instance().await;
    let cloud = &instance.cloud;
    let apps = installed(&cloud.db).await;
    let stores = Stores::new(
        cloud.db.clone(),
        cloud.owner.clone(),
        Arc::new(PlainVault),
        Limits::default(),
    );

    let starts: Vec<_> = apps
        .into_iter()
        .map(|app| tokio::spawn(first_use(stores.clone(), app)))
        .collect();
    let mut refused = Vec::new();
    for start in starts {
        refused.extend(start.await.unwrap().err().map(|error| error.to_string()));
    }

    let roles = roles_of(&cloud.db).await;
    drop((stores, instance));
    let base = std::env::var("DATABASE_URL").unwrap();
    drop_roles(&mut PgConnection::connect(&base).await.unwrap(), &roles).await;
    assert_eq!(refused, Vec::<String>::new());
}

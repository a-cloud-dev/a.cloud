mod support;

use acloud_core::agents::READ;
use serde_json::json;
use sqlx::PgPool;

use support::{Fixture, call, connect, start, text, token};

const UNREADABLE: &[&str] = &[
    "not json",
    "[]",
    r#"{"allowExternalMcp":"false"}"#,
    r#"{"allowExternalMcp":null}"#,
    r#"{"disabledApps":"files"}"#,
    r#"{"disabledApps":["files",7]}"#,
];

async fn is_closed(fixture: &Fixture, secret: &str, stored: &str) {
    let client = connect(fixture, secret).await;
    let listed = client.list_all_tools().await.unwrap_or_default();
    assert!(listed.is_empty(), "{stored} lists {}", listed.len());
    let answer = call(&client, "list_folder", json!({})).await;
    assert_eq!(answer.is_error, Some(true), "{stored}");
    assert!(
        text(&answer).contains("external MCP access is unavailable"),
        "{stored}: {}",
        text(&answer)
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_policy_that_cannot_be_read_closes_external_access_and_is_not_kept(pool: PgPool) {
    let fixture = start(pool.clone()).await;
    let root = fixture.cloud.files.root(fixture.user).await;
    assert!(root.is_ok());
    let folder = root.map(|entry| entry.node.id).unwrap_or_default();
    let secret = token(&fixture, READ, &[folder]).await;

    for stored in UNREADABLE {
        let saved = fixture.cloud.settings.set("ai.settings", stored).await;
        assert!(saved.is_ok());
        is_closed(&fixture, &secret, stored).await;
    }

    let renamed = sqlx::query("ALTER TABLE settings RENAME TO settings_gone");
    assert!(renamed.execute(&pool).await.is_ok());
    is_closed(&fixture, &secret, "a failing database").await;
    let restored = sqlx::query("ALTER TABLE settings_gone RENAME TO settings");
    assert!(restored.execute(&pool).await.is_ok());

    let cleared = sqlx::query("DELETE FROM settings WHERE key = 'ai.settings'");
    assert!(cleared.execute(&pool).await.is_ok());
    let client = connect(&fixture, &secret).await;
    let listed = client.list_all_tools().await.unwrap_or_default();
    assert!(!listed.is_empty(), "nothing stored keeps the default");
}

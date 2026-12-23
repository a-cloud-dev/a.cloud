mod support;

use acloud_core::agents::READ;
use acloud_core::testing::settings;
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

    assert!(settings::hide(&pool).await.is_ok());
    is_closed(&fixture, &secret, "a failing database").await;
    assert!(settings::show(&pool).await.is_ok());

    assert!(settings::forget(&pool, "ai.settings").await.is_ok());
    let client = connect(&fixture, &secret).await;
    let listed = client.list_all_tools().await.unwrap_or_default();
    assert!(!listed.is_empty(), "nothing stored keeps the default");
}

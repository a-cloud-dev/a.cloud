use std::io::Cursor;

use acloud_core::Cloud;
use acloud_core::identity::{AuditEvent, AuditFilter};
use acloud_core::testing::holds::refuse_audit_rows;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

const BROWSER: &str = "A browser of the test";

fn rule(name: &str) -> Value {
    json!({
        "name": name,
        "description": "",
        "effect": "deny",
        "actions": ["files.share.link"],
        "principal": null,
        "scope": null,
        "condition": "always",
        "conditionRole": null,
        "enabled": true
    })
}

fn settings(name: &str, links_enabled: bool) -> Value {
    json!({
        "name": name,
        "language": "de",
        "startPage": "files",
        "linksEnabled": links_enabled,
        "linkExpiryDays": 30,
        "linkPasswordRequired": true
    })
}

fn embeddings(model: &str) -> Value {
    json!({
        "enabled": true,
        "remote": true,
        "endpoint": "https://api.example.org/v1",
        "model": model,
        "rerank": true,
        "confirmRemote": true
    })
}

fn picture(shade: u8) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbImage::from_pixel(40, 40, image::Rgb([shade, 30, 30]))
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode");
    out
}

struct Admin {
    app: Application,
    account: app::support::Account,
}

impl Admin {
    async fn of(app: Application) -> Self {
        let account = support::member(&app, "root", true).await;
        Self { app, account }
    }

    async fn cloud(&self) -> laravel::prelude::Inject<Cloud> {
        self.app.resolve::<Cloud>().await
    }

    async fn rules(&self) -> Vec<(i64, String)> {
        let cloud = self.cloud().await;
        let rules = cloud.iam.list_rules(self.account.user.id).await;
        rules
            .expect("rules")
            .into_iter()
            .map(|rule| (rule.id, rule.name))
            .collect()
    }

    async fn send(&self, method: &str, path: &str, body: Value) -> TestResponse {
        let request = match method {
            "POST" => self.app.post(path),
            "PUT" => self.app.put(path),
            _ => self.app.delete(path),
        };
        request
            .acting_as(&self.account)
            .header("user-agent", BROWSER)
            .header("accept", "application/json")
            .json(body)
            .await
    }

    async fn send_logo(&self, shade: u8) -> TestResponse {
        self.app
            .post("/admin/settings/logo")
            .acting_as(&self.account)
            .header("user-agent", BROWSER)
            .body(picture(shade))
            .await
    }

    async fn rows(&self, action: &str) -> Vec<AuditEvent> {
        let filter = AuditFilter {
            action: Some(action.to_owned()),
            ..AuditFilter::default()
        };
        let cloud = self.cloud().await;
        cloud
            .identity
            .audit
            .search(&filter, 100)
            .await
            .expect("rows")
    }
}

#[laravel::test(app = support::app)]
#[ignore = "red until every write has a Tx: the change is stored without its audit row"]
async fn a_rule_changes_only_together_with_its_audit_row(app: Application) {
    let admin = Admin::of(app).await;
    admin
        .send("POST", "/admin/iam/rules", rule("Kept"))
        .await
        .assert_ok();
    let before = admin.rules().await;
    let path = format!("/admin/iam/rules/{}", before[0].0);
    refuse_audit_rows(&admin.cloud().await.db)
        .await
        .expect("refused");

    for (method, path) in [
        ("POST", "/admin/iam/rules"),
        ("PUT", path.as_str()),
        ("DELETE", path.as_str()),
    ] {
        admin
            .send(method, path, rule("Changed"))
            .await
            .assert_status(500);
        assert_eq!(admin.rules().await, before, "{method}");
    }
}

#[laravel::test(app = support::app)]
#[ignore = "red until every write has a Tx: the change is stored without its audit row"]
async fn the_settings_and_their_link_rule_change_only_together_with_the_audit_row(
    app: Application,
) {
    let admin = Admin::of(app).await;
    let cloud = admin.cloud().await;
    let before = cloud.instance.read().await.expect("settings");
    refuse_audit_rows(&cloud.db).await.expect("refused");

    admin
        .send("PUT", "/admin/settings", settings("Changed", false))
        .await
        .assert_status(500);

    assert_eq!(cloud.instance.read().await.expect("settings"), before);
    assert_eq!(
        cloud.settings.get("instance.name").await.expect("name"),
        None
    );
    assert!(admin.rules().await.is_empty());
}

#[laravel::test(app = support::app)]
#[ignore = "red until every write has a Tx: the change is stored without its audit row"]
async fn the_logo_changes_only_together_with_its_audit_row(app: Application) {
    let admin = Admin::of(app).await;
    let cloud = admin.cloud().await;
    admin.send_logo(200).await.assert_no_content();
    let before = cloud.instance.logo().await.expect("logo");
    refuse_audit_rows(&cloud.db).await.expect("refused");

    admin.send_logo(20).await.assert_status(500);
    assert_eq!(cloud.instance.logo().await.expect("logo"), before);

    admin
        .send("DELETE", "/admin/settings/logo", json!({}))
        .await
        .assert_status(500);
    assert_eq!(cloud.instance.logo().await.expect("logo"), before);
}

#[laravel::test(app = support::app)]
#[ignore = "red until every write has a Tx: the change is stored without its audit row"]
async fn the_search_settings_change_whole_and_only_together_with_the_audit_row(app: Application) {
    let admin = Admin::of(app).await;
    let cloud = admin.cloud().await;
    let path = "/admin/search/settings";
    admin
        .send("PUT", path, embeddings("kept"))
        .await
        .assert_ok();
    let before = cloud.search.embedding_settings().await.expect("settings");
    refuse_audit_rows(&cloud.db).await.expect("refused");

    admin
        .send("PUT", path, json!({ "enabled": false, "remote": false }))
        .await
        .assert_status(500);

    let after = cloud.search.embedding_settings().await.expect("settings");
    assert_eq!(after, before);
}

#[laravel::test(app = support::app)]
#[ignore = "red until every write has a Tx: the change is stored without its audit row"]
async fn the_audit_rows_of_settings_and_rules_say_who_from_where_and_with_what(app: Application) {
    let admin = Admin::of(app).await;
    admin
        .send("POST", "/admin/iam/rules", rule("Mine"))
        .await
        .assert_ok();
    admin
        .send("PUT", "/admin/settings", settings("Acme", false))
        .await
        .assert_redirect();
    admin.send_logo(200).await.assert_no_content();
    admin
        .send("DELETE", "/admin/settings/logo", json!({}))
        .await
        .assert_redirect();
    admin
        .send("PUT", "/admin/search/settings", embeddings("small"))
        .await
        .assert_ok();

    for (action, count) in [
        ("iam.rule.create", 2),
        ("instance.settings.update", 1),
        ("instance.logo.set", 1),
        ("instance.logo.remove", 1),
        ("search.embeddings.configure", 1),
    ] {
        let rows = admin.rows(action).await;
        assert_eq!(rows.len(), count, "{action}");
        for row in rows {
            assert_eq!(row.actor_id, Some(admin.account.user.id), "{action}");
            assert_eq!(row.actor_name, "root", "{action}");
            assert_eq!(row.user_agent, BROWSER, "{action}");
            assert!(row.ip.parse::<std::net::IpAddr>().is_ok(), "{action}");
        }
    }
}

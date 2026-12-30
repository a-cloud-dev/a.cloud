use acloud_base::audit::note;
use acloud_base::audit::{Event, Outcome};
use acloud_core::Cloud;
use laravel::testing::prelude::*;

use crate::audit::events::events;
use crate::support;

fn event(actor: &str, action: &str, label: &str) -> Event {
    Event {
        actor_id: None,
        actor_name: actor.to_owned(),
        action: action.to_owned(),
        outcome: Outcome::Ok,
        object_type: "file".to_owned(),
        object_id: "1".to_owned(),
        object_label: label.to_owned(),
        ip: "203.0.113.5".to_owned(),
        user_agent: "test".to_owned(),
        details: std::collections::BTreeMap::new(),
    }
}

#[laravel::test(app = support::app)]
async fn only_administrators_export_the_audit_log(app: Application) {
    let member = support::member(&app, "alice", false).await;
    support::member(&app, "root", true).await;

    app.get("/admin/audit/export")
        .acting_as(&member)
        .await
        .assert_forbidden();
}

async fn seeded_export(app: &Application, admin: &app::support::Account) -> String {
    let cloud = app.resolve::<Cloud>().await;
    note(
        &cloud.base,
        event("=HYPERLINK(\"x\")", "export.kept", "+cmd|calc"),
    )
    .await
    .expect("record");
    note(&cloud.base, event("carol", "export.kept", "@sum"))
        .await
        .expect("record");
    note(&cloud.base, event("dave", "export.other", "ignored"))
        .await
        .expect("record");

    let response = app
        .get("/admin/audit/export?action=export.kept")
        .acting_as(admin)
        .with_session(crate::support::confirmed())
        .await;
    response.assert_ok();
    response.text()
}

#[laravel::test(app = support::app)]
async fn the_export_follows_the_filters_and_defuses_formulas(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let body = seeded_export(&app, &admin).await;
    let lines: Vec<&str> = body.lines().collect();

    assert_eq!(lines.len(), 3, "{body}");
    assert!(lines[0].starts_with("id,time,actor,action"));
    assert!(body.contains("'=HYPERLINK"));
    assert!(body.contains("'+cmd|calc"));
    assert!(body.contains("'@sum"));
    assert!(!body.contains("ignored"));
    assert!(!body.contains(",=HYPERLINK") && !body.contains("\"=HYPERLINK"));
}

#[laravel::test(app = support::app)]
async fn the_export_is_itself_audited(app: Application) {
    let admin = support::member(&app, "root", true).await;
    seeded_export(&app, &admin).await;

    assert_eq!(events(&app, "admin.audit.export").await.len(), 1);
}

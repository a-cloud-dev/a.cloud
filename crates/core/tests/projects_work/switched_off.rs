use std::collections::BTreeMap;

use acloud_core::notifications::NewNotification;
use acloud_core::projects::NewRule;

use super::*;

async fn switch_off(w: &World, apps: &str) {
    w.cloud
        .settings
        .set("instance.apps_off", apps)
        .await
        .expect("setting");
}

fn mention(app: &str) -> NewNotification<'_> {
    NewNotification {
        app,
        kind: "mention",
        title: "You were mentioned",
        details: BTreeMap::new(),
        href: None,
    }
}

#[sqlx::test]
async fn a_switched_off_app_sends_no_reminders_runs_no_rules_and_pushes_nothing(db: PgPool) {
    let w = world(db);
    let owner = user(&w, "off-owner").await;
    let board = project(&w, owner, "OFF", "kanban").await;
    let issue = issue_of(&w, owner, &board, "Pay the invoice", "Task", None).await;
    let patch = IssuePatch {
        assignee_id: Some(Some(owner)),
        due_date: Some(Some("2000-01-01".to_owned())),
        ..IssuePatch::default()
    };
    let projects = &w.cloud.projects;
    projects
        .update_issue(owner, issue.issue.id, &patch)
        .await
        .expect("patch");
    let rule = NewRule {
        name: "Urgent".to_owned(),
        event: "created".to_owned(),
        to_status_id: None,
        action: "priority".to_owned(),
        argument: "5".to_owned(),
    };
    projects
        .add_rule(owner, board.id, &rule)
        .await
        .expect("rule");

    switch_off(&w, "wiki,projects").await;
    assert_eq!(projects.remind_due().await.expect("reminders"), 0);
    assert_eq!(
        projects
            .apply_rules(issue.issue.id, "created")
            .await
            .expect("rules"),
        0
    );
    for app in ["wiki", "projects"] {
        let pushed = w.cloud.notifications.push(owner, mention(app)).await;
        assert_eq!(pushed.expect("push"), 0, "{app}");
    }

    switch_off(&w, "").await;
    assert_eq!(projects.remind_due().await.expect("reminders"), 1);
    assert_eq!(
        projects
            .apply_rules(issue.issue.id, "created")
            .await
            .expect("rules"),
        1
    );
    let pushed = w.cloud.notifications.push(owner, mention("wiki")).await;
    assert!(pushed.expect("push") > 0);
}

#![expect(dead_code, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use acloud_core::Cloud;
use acloud_core::notifications::NewNotification;
use acloud_core::projects::{IssuePatch, NewIssue, NewProject, NewRule};
use app::support::project_work;
use laravel::testing::prelude::*;

fn mention(app: &str) -> NewNotification<'_> {
    NewNotification {
        app,
        kind: "mention",
        title: "You were mentioned",
        details: BTreeMap::new(),
        href: None,
    }
}

async fn switch_off(cloud: &Cloud, apps: &str) {
    cloud
        .settings
        .set("instance.apps_off", apps)
        .await
        .expect("setting");
}

async fn feed_apps(cloud: &Cloud, user_id: i64) -> Vec<String> {
    let feed = app::support::notification_feed::feed(cloud, user_id)
        .await
        .expect("feed");
    let mut apps: Vec<String> = feed.items.into_iter().map(|item| item.app).collect();
    apps.sort();
    assert_eq!(usize::try_from(feed.unread).ok(), Some(apps.len()));
    apps
}

#[laravel::test(app = support::app)]
async fn the_feed_drops_notifications_of_switched_off_apps(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    for name in ["files", "wiki", "projects"] {
        cloud
            .notifications
            .push(alice.user.id, mention(name))
            .await
            .expect("push");
    }
    assert_eq!(
        feed_apps(&cloud, alice.user.id).await,
        ["files", "projects", "wiki"]
    );
    switch_off(&cloud, "wiki,projects").await;
    assert_eq!(feed_apps(&cloud, alice.user.id).await, ["files"]);
}

async fn board(cloud: &Cloud, owner: i64) -> i64 {
    let fields = NewProject {
        key: "OFF".to_owned(),
        name: "Switched off".to_owned(),
        kind: "kanban".to_owned(),
        color: None,
        lead_id: None,
        description: None,
    };
    let board = cloud.projects.create(owner, &fields).await;
    let board = board.expect("project").id;
    let rule = NewRule {
        name: "Urgent".to_owned(),
        event: "created".to_owned(),
        to_status_id: None,
        action: "priority".to_owned(),
        argument: "5".to_owned(),
    };
    let added = cloud.projects.add_rule(owner, board, &rule).await;
    added.expect("rule");
    board
}

async fn overdue_issue(cloud: &Cloud, owner: i64, board: i64) -> i64 {
    let config = cloud.projects.config(owner, board).await.expect("config");
    let fields = NewIssue {
        type_id: config.types.first().expect("type").id,
        summary: "Pay the invoice".to_owned(),
        ..NewIssue::default()
    };
    let issue = cloud.projects.create_issue(owner, board, &fields).await;
    let issue = issue.expect("issue").issue.id;
    let patch = IssuePatch {
        assignee_id: Some(Some(owner)),
        due_date: Some(Some("2000-01-01".to_owned())),
        ..IssuePatch::default()
    };
    let patched = cloud.projects.update_issue(owner, issue, &patch).await;
    patched.expect("patch");
    issue
}

#[derive(Debug, PartialEq, Eq)]
struct Effects {
    reminders: u64,
    rules: usize,
    wiki_notices: bool,
    project_notices: bool,
}

async fn pushed(cloud: &Cloud, user: i64, app: &str) -> bool {
    let pushed = cloud.notifications.push(user, mention(app)).await;
    pushed.expect("push") > 0
}

async fn effects(cloud: &Cloud, user: i64, issue: i64) -> Effects {
    let ran = project_work::run_rules(cloud, issue, "created").await;
    Effects {
        reminders: project_work::remind_due(cloud).await.expect("reminders"),
        rules: ran.expect("rules"),
        wiki_notices: pushed(cloud, user, "wiki").await,
        project_notices: pushed(cloud, user, "projects").await,
    }
}

#[laravel::test(app = support::app)]
async fn a_switched_off_app_sends_no_reminders_runs_no_rules_and_pushes_nothing(app: Application) {
    let alice = support::member(&app, "alice", false).await.user.id;
    let cloud = app.resolve::<Cloud>().await;
    let board = board(&cloud, alice).await;
    let issue = overdue_issue(&cloud, alice, board).await;

    switch_off(&cloud, "wiki,projects").await;
    let silent = Effects {
        reminders: 0,
        rules: 0,
        wiki_notices: false,
        project_notices: false,
    };
    assert_eq!(effects(&cloud, alice, issue).await, silent);

    switch_off(&cloud, "").await;
    let busy = Effects {
        reminders: 1,
        rules: 1,
        wiki_notices: true,
        project_notices: true,
    };
    assert_eq!(effects(&cloud, alice, issue).await, busy);
}

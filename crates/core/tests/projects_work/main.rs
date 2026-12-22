#![expect(dead_code, clippy::expect_used)]

#[path = "../it/common.rs"]
mod common;

use acloud_core::Error;
use acloud_core::projects::model::{IssueDetail, IssuePatch, NewIssue, Project, Role};
use acloud_core::projects::{ConfigChange, MoveTo, NewProject, Search, SprintStart};
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn project(w: &World, owner: i64, key: &str, kind: &str) -> Project {
    w.cloud
        .projects
        .create(
            owner,
            &NewProject {
                key: key.to_owned(),
                name: format!("Project {key}"),
                kind: kind.to_owned(),
                color: None,
                lead_id: None,
                description: None,
            },
        )
        .await
        .expect("project")
}

async fn issue_of(
    w: &World,
    user: i64,
    project: &Project,
    summary: &str,
    type_name: &str,
    parent: Option<i64>,
) -> IssueDetail {
    let config = w
        .cloud
        .projects
        .config(user, project.id)
        .await
        .expect("config");
    let kind = config
        .types
        .iter()
        .find(|t| t.name == type_name)
        .expect("type")
        .id;
    w.cloud
        .projects
        .create_issue(
            user,
            project.id,
            &NewIssue {
                type_id: kind,
                summary: summary.to_owned(),
                parent_id: parent,
                ..NewIssue::default()
            },
        )
        .await
        .expect("issue")
}

async fn found(w: &World, user: i64, query: &str) -> Result<Vec<String>, Error> {
    let page = w
        .cloud
        .projects
        .search(
            user,
            &Search {
                query,
                offset: 0,
                limit: 100,
            },
        )
        .await?;
    Ok(page.issues.into_iter().map(|i| i.key).collect())
}

fn text(body: &str) -> serde_json::Value {
    json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":body}]}]})
}

mod configuration;
mod queries;
mod sprints_changes;
mod switched_off;

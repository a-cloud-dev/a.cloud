use acloud_base::Ask;
use acloud_base::audit::search;
use acloud_base::audit::{Filter, Recorded};
use acloud_core::files::Permissions;
use acloud_core::iam::Principal;
use acloud_core::shares::NewGrantee;
use sqlx::PgPool;

use crate::kit::*;

async fn events(w: &World, prefix: &str) -> Vec<Recorded> {
    search(
        &mut w.cloud.base.connection().await.expect("connection"),
        &Filter {
            action: Some(prefix.to_owned()),
            ..Filter::default()
        },
        &Ask::first(100),
    )
    .await
    .expect("audit")
    .items
}

#[sqlx::test]
async fn rule_changes_and_rule_denials_are_audited(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let ann_root = root_id(&w, ann).await;
    let ben_root = root_id(&w, ben).await;
    let hers = dir(&w, ann, ann_root, "d").await.node.id;
    let his = dir(&w, ben, ben_root, "d").await.node.id;
    let made = crate::rule(&w.cloud, root, &crate::deny("tmp", &["files.share.link"])).await;
    let mut fields = crate::deny("tmp2", &["files.share.link"]);
    fields.enabled = false;
    w.cloud
        .iam
        .update_rule(&w.cloud.by(root), made.id, &fields)
        .await
        .expect("update");
    w.cloud
        .iam
        .delete_rule(&w.cloud.by(root), made.id)
        .await
        .expect("delete");
    let created = events(&w, "iam.rule.").await;
    let actions: Vec<&str> = created.iter().map(|e| e.action.as_str()).collect();
    for wanted in ["iam.rule.create", "iam.rule.update", "iam.rule.delete"] {
        assert!(actions.contains(&wanted), "{wanted}");
    }
    assert!(created.iter().all(|e| e.actor_name == "root"));
    assert!(events(&w, "iam.decision.").await.is_empty());
    let mut no_links = crate::deny("Ben may not link", &["files.share.link"]);
    no_links.principal = Some(Principal::User(ben));
    crate::rule(&w.cloud, root, &no_links).await;
    let link = || terms(Permissions::VIEWER);
    assert!(
        w.cloud
            .shares
            .create(ben, his, NewGrantee::Link, link())
            .await
            .is_err()
    );
    let denied = events(&w, "iam.decision.deny").await;
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0].actor_name, "ben");
    assert_eq!(
        denied[0].details.0.get("action").map(String::as_str),
        Some("files.share.link")
    );
    w.cloud
        .shares
        .create(ann, hers, NewGrantee::Link, link())
        .await
        .expect("others are unaffected");
    assert_eq!(events(&w, "iam.decision.deny").await.len(), 1);
}

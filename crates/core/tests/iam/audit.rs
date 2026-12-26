use acloud_base::audit::search;
use acloud_base::audit::{Filter, Recorded};
use acloud_base::{ADMINISTER, Ask, Ctx, Error, Gate, Verdict};
use acloud_core::iam::Principal;
use acloud_core::shares::{Grantee, NewGrantee};
use acloud_files::Permissions;
use acloud_files::shares::link;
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
    let reading = || terms(Permissions::READ);
    assert!(
        w.cloud
            .shares
            .create(ben, his, NewGrantee::Link, reading())
            .await
            .is_err()
    );
    w.cloud.iam.drain_refusals().await;
    let denied = events(&w, "iam.decision.deny").await;
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0].actor_name, "ben");
    assert_eq!(
        denied[0].details.0.get("action").map(String::as_str),
        Some("files.share.link")
    );
    w.cloud
        .shares
        .create(ann, hers, NewGrantee::Link, reading())
        .await
        .expect("others are unaffected");
    w.cloud.iam.drain_refusals().await;
    assert_eq!(events(&w, "iam.decision.deny").await.len(), 1);
}

#[sqlx::test]
async fn a_refusal_through_a_link_names_its_visitor_and_not_who_shared_it(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ben = user(&w, "ben").await;
    let home = root_id(&w, ben).await;
    let folder = dir(&w, ben, home, "d").await.node.id;
    let shared = w
        .cloud
        .shares
        .create(ben, folder, NewGrantee::Link, terms(Permissions::READ))
        .await
        .expect("a link");
    let Grantee::Link { token, .. } = shared.grantee else {
        panic!("a link");
    };
    crate::rule(
        &w.cloud,
        root,
        &crate::deny("No links", &["files.share.link"]),
    )
    .await;

    let mut c = w.cloud.base.connection().await.expect("connection");
    let opened = link(&mut c, &w.cloud.iam, &token).await;
    drop(c);
    w.cloud.iam.drain_refusals().await;

    assert!(matches!(opened, Err(Error::NotFound)));
    let denied = events(&w, "iam.decision.deny").await;
    assert_eq!(denied.len(), 1);
    assert_eq!(
        denied[0].actor_name,
        format!("visitor of link {}", shared.id)
    );
    assert_eq!(denied[0].actor_id, None);
    assert!(!format!("{denied:?}").contains(&token));
}

#[sqlx::test]
async fn who_demands_to_administer_is_recorded_and_who_only_asks_is_not(db: PgPool) {
    let w = world(db);
    let ben = user(&w, "ben").await;
    let mut c = w.cloud.base.connection().await.expect("connection");
    let ctx = Ctx::person(ben, &w.cloud.iam);

    let asked = w.cloud.iam.allows(&mut c, ctx.actor, ADMINISTER).await;
    w.cloud.iam.drain_refusals().await;
    let after_asking = events(&w, "iam.decision.deny").await;
    let demanded = ctx.require(&mut c, ADMINISTER).await;
    w.cloud.iam.drain_refusals().await;

    assert!(matches!(asked, Ok(Verdict::Refused(Some(_)))));
    assert!(after_asking.is_empty());
    assert!(matches!(demanded, Err(Error::Forbidden)));
    let denied = events(&w, "iam.decision.deny").await;
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0].actor_name, "ben");
    assert_eq!(
        denied[0].details.0.get("action").map(String::as_str),
        Some(ADMINISTER)
    );
}

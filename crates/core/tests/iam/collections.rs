use acloud_core::collections::Role;
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn a_rule_can_take_writing_away_from_a_calendar_editor_and_the_explainer_says_so(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let resource = calendar(&w, ann).await;
    share(&w, ann, ben, Role::Edit).await;
    assert_eq!(grants(&w, ben, "ann").await, [true, true, false]);
    let frozen = crate::deny("Frozen calendar", &["collections.items.write"]);
    let made = crate::rule(&w.cloud, root, &crate::scoped(frozen, resource)).await;
    assert_eq!(grants(&w, ben, "ann").await, [true, false, false]);
    let explained = w
        .cloud
        .iam
        .explain(root, ben, "collections.items.write", resource)
        .await
        .expect("explain");
    assert!(!explained.decision.allowed);
    assert_eq!(explained.decision.denying_rule(), Some(made.id));
    w.cloud
        .iam
        .delete_rule(root, made.id)
        .await
        .expect("delete");
    assert_eq!(grants(&w, ben, "ann").await, [true, true, false]);
}

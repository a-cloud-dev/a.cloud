use crate::common::*;
use acloud_base::{Ctx, Error};
use acloud_core::iam::{Condition, Effect, Principal, RuleFields};
use acloud_core::testing::history as past;
use acloud_core::testing::notices::listed;
use acloud_files::Permissions;
use acloud_files::history::{self, activity, comments};
use acloud_files::previews::{self, Previews, Size};
use acloud_files::versions::{self, Of};
use sqlx::PgPool;

struct Shared {
    w: World,
    ann: i64,
    bob: i64,
    carl: i64,
    node: i64,
}

async fn shared(pool: PgPool) -> Shared {
    let w = world(pool);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let carl = user(&w, "carl").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let node = file(&w, ann, docs, "a.txt", "one").await.node.id;
    file(&w, ann, docs, "a.txt", "second").await;
    share_with(&w, ann, docs, bob, Permissions::READ).await;
    Shared {
        w,
        ann,
        bob,
        carl,
        node,
    }
}

async fn comments_told(w: &World, person: i64) -> usize {
    let told = listed(&w.cloud.base, person, None).await.unwrap();
    told.iter()
        .filter(|notice| notice.kind == "comment")
        .count()
}

#[sqlx::test]
async fn a_comment_its_activity_and_its_notice_come_and_go_together(pool: PgPool) {
    let s = shared(pool.clone()).await;
    let (db, gate) = one_connection_and_gate(&pool).await;
    let ctx = Ctx::person(s.bob, &gate);
    let before = {
        let mut c = db.connection().await.unwrap();
        activity(&mut c, &ctx, s.node).await.unwrap().len()
    };

    let mut tx = db.begin();
    history::comment(&mut tx, &ctx, s.node, "nice")
        .await
        .unwrap();
    drop(tx);
    let mut c = db.connection().await.unwrap();
    assert!(comments(&mut c, &ctx, s.node).await.unwrap().is_empty());
    assert_eq!(activity(&mut c, &ctx, s.node).await.unwrap().len(), before);
    drop(c);
    assert_eq!(comments_told(&s.w, s.ann).await, 0);

    let mut tx = db.begin();
    let said = history::comment(&mut tx, &ctx, s.node, " nice ")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!((said.body.as_str(), said.can_delete), ("nice", true));
    assert_eq!(said.author.as_deref(), Some("bob"));
    let mut c = db.connection().await.unwrap();
    let last = activity(&mut c, &ctx, s.node).await.unwrap().remove(0);
    assert_eq!(
        (last.kind.as_str(), last.actor_id),
        ("commented", Some(s.bob))
    );
    for (person, notices) in [(s.ann, 1), (s.bob, 0), (s.carl, 0)] {
        assert_eq!(comments_told(&s.w, person).await, notices);
    }
}

#[sqlx::test]
async fn a_comment_is_deleted_by_its_author_or_the_owner_of_the_file(pool: PgPool) {
    let s = shared(pool).await;
    for person in [s.ann, s.bob, s.bob] {
        past::comment(&s.w.cloud, person, s.node, "x")
            .await
            .unwrap();
    }
    let as_person = |person| Ctx::person(person, &s.w.cloud.iam);
    let mut tx = s.w.cloud.base.begin();
    let c = tx.conn().await.unwrap();
    let seen = comments(c, &as_person(s.bob), s.node).await.unwrap();
    let may: Vec<bool> = seen.iter().map(|one| one.can_delete).collect();
    assert_eq!(may, [false, true, true]);
    let ids: Vec<i64> = seen.iter().map(|one| one.id).collect();

    let mut deleted =
        async |person, id| history::delete_comment(&mut tx, &as_person(person), s.node, id).await;
    assert!(matches!(
        deleted(s.bob, ids[0]).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        deleted(s.carl, ids[0]).await,
        Err(Error::NotFound)
    ));
    deleted(s.bob, ids[1]).await.unwrap();
    deleted(s.ann, ids[2]).await.unwrap();
    assert!(matches!(deleted(s.bob, ids[1]).await, Err(Error::NotFound)));
}

#[sqlx::test]
async fn old_versions_and_the_past_are_seen_only_by_who_sees_the_file(pool: PgPool) {
    let s = shared(pool).await;
    let mut c = s.w.cloud.base.connection().await.unwrap();
    let owner = Ctx::person(s.ann, &s.w.cloud.iam);
    let old = versions::list(&mut c, &owner, Of::Node(s.node))
        .await
        .unwrap();
    assert_eq!(old.len(), 1);
    let ids = [old[0].id];
    let reader = Ctx::person(s.bob, &s.w.cloud.iam);
    let read = versions::list(&mut c, &reader, Of::Ids(&ids)).await;
    assert_eq!(read.unwrap(), old);

    let stranger = Ctx::person(s.carl, &s.w.cloud.iam);
    let read = versions::list(&mut c, &stranger, Of::Ids(&ids)).await;
    assert!(read.unwrap().is_empty());
    assert!(matches!(
        versions::list(&mut c, &stranger, Of::Node(s.node)).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        activity(&mut c, &stranger, s.node).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        comments(&mut c, &stranger, s.node).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn a_preview_belongs_to_one_state_of_the_file(pool: PgPool) {
    let s = shared(pool).await;
    let etag =
        s.w.cloud
            .files()
            .find(s.ann, s.node)
            .await
            .unwrap()
            .node
            .etag;
    let painted = Previews {
        small: b"s".to_vec(),
        large: b"l".to_vec(),
    };
    let stale = past::keep_preview(&s.w.cloud, s.node, "old", &painted).await;
    assert!(matches!(stale, Err(Error::Changed)));
    past::keep_preview(&s.w.cloud, s.node, &etag, &painted)
        .await
        .unwrap();
    let mut c = s.w.cloud.base.connection().await.unwrap();
    for (of, size, shown) in [
        (etag.as_str(), Size::Small, Some(painted.small)),
        (etag.as_str(), Size::Large, Some(painted.large)),
        ("old", Size::Small, None),
    ] {
        let found = previews::show(&mut c, s.node, of, size).await.unwrap();
        assert_eq!(found, shown);
    }
}

async fn deny_reading(w: &World, person: i64) {
    let admin = user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(admin)
        .execute(&w.db)
        .await
        .unwrap();
    let rule = RuleFields {
        name: "No reading".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(Principal::User(person)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    w.cloud
        .iam
        .create_rule(&w.cloud.by(admin), &rule)
        .await
        .unwrap();
}

#[sqlx::test]
async fn the_past_of_a_file_a_rule_forbids_to_read_is_refused_and_not_told(pool: PgPool) {
    let s = shared(pool).await;
    let old = past::versions(&s.w.cloud, s.bob, s.node).await.unwrap();
    past::comment(&s.w.cloud, s.bob, s.node, "x").await.unwrap();
    deny_reading(&s.w, s.bob).await;

    past::comment(&s.w.cloud, s.ann, s.node, "secret")
        .await
        .unwrap();

    assert_eq!(comments_told(&s.w, s.bob).await, 0);
    let ctx = Ctx::person(s.bob, &s.w.cloud.iam);
    let mut tx = s.w.cloud.base.begin();
    let c = tx.conn().await.unwrap();
    let refused = [
        versions::list(c, &ctx, Of::Node(s.node)).await.err(),
        versions::list(c, &ctx, Of::Ids(&[old[0].id])).await.err(),
        activity(c, &ctx, s.node).await.err(),
        comments(c, &ctx, s.node).await.err(),
        history::comment(&mut tx, &ctx, s.node, "y").await.err(),
        history::delete_comment(&mut tx, &ctx, s.node, 1)
            .await
            .err(),
    ];
    for error in refused {
        assert!(matches!(error, Some(Error::Forbidden)), "{error:?}");
    }
}

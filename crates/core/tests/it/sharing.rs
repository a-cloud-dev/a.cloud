use crate::common::*;
use acloud_base::Error;
use acloud_core::testing::filing::Target;
use acloud_core::testing::history;
use acloud_files::Permissions;
use acloud_files::shares::Grantee;
use sqlx::PgPool;

fn target(parent_id: i64, name: &str) -> Target {
    Target {
        parent_id,
        name: name.to_owned(),
        is_overwrite: false,
    }
}

#[sqlx::test]
async fn strangers_get_not_found_and_viewers_get_forbidden(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let cat = user(&w, "cat").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let f = file(&w, ann, docs, "a.txt", "x").await.node.id;
    share_with(&w, ann, docs, bob, Permissions::READ).await;

    assert!(matches!(
        w.cloud.files().find(cat, f).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().children(cat, docs).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().trash(cat, f).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().set_starred(cat, f, true).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().upload_limit(cat, docs).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        try_file(&w, cat, docs, "z", "x").await,
        Err(Error::NotFound)
    ));

    let seen = w.cloud.files().find(bob, f).await.unwrap();
    assert_eq!(seen.permissions, Permissions::READ);
    assert!(matches!(
        w.cloud.files().trash(bob, f).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        try_file(&w, bob, docs, "z", "x").await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        w.cloud.files().create_dir(bob, docs, "d").await,
        Err(Error::Forbidden)
    ));
    let bob_root = root_id(&w, bob).await;
    assert!(matches!(
        w.cloud
            .files()
            .relocate(bob, f, target(bob_root, "mine.txt"))
            .await,
        Err(Error::Forbidden)
    ));
}

#[sqlx::test]
async fn mounts_agree_between_root_listing_resolve_and_shared_with(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let cat = user(&w, "cat").await;
    let (ar, br, cr) = (
        root_id(&w, ann).await,
        root_id(&w, bob).await,
        root_id(&w, cat).await,
    );
    let a_docs = dir(&w, ann, ar, "docs").await.node.id;
    let c_docs = dir(&w, cat, cr, "docs").await.node.id;
    let a_misc = dir(&w, ann, ar, "misc").await.node.id;
    dir(&w, bob, br, "docs").await;
    file(&w, ann, a_docs, "a.txt", "aaa").await;
    share_with(&w, ann, a_docs, bob, Permissions::READ).await;
    share_with(&w, cat, c_docs, bob, Permissions::EDITOR).await;
    share_with(&w, ann, a_misc, bob, Permissions::READ).await;

    let listing = w.cloud.files().children(bob, br).await.unwrap();
    let names: Vec<_> = listing.iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(names, ["docs", "docs (ann)", "docs (cat)", "misc"]);
    let shared = w.cloud.files().shared_with(bob).await.unwrap();
    let shared_names: Vec<_> = shared.iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(shared_names, ["docs (ann)", "docs (cat)", "misc"]);
    for entry in &listing {
        let resolved = w
            .cloud
            .files()
            .resolve(bob, &path(&[&entry.name]))
            .await
            .unwrap();
        assert_eq!(resolved.node.id, entry.node.id);
        assert_eq!(resolved.name, entry.name);
        assert_eq!(resolved.permissions, entry.permissions);
    }
    let deep = w
        .cloud
        .files()
        .resolve(bob, &path(&["docs (ann)", "a.txt"]))
        .await
        .unwrap();
    assert_eq!(deep.permissions, Permissions::READ);
    assert_eq!(deep.name, "a.txt");
    let mount = w.cloud.files().find(bob, a_docs).await.unwrap();
    assert!(mount.is_mount);
    assert_eq!(mount.name, "docs (ann)");
    let crumbs = w.cloud.files().crumbs(bob, deep.node.id).await.unwrap();
    let crumb_names: Vec<_> = crumbs.iter().map(|crumb| crumb.name.as_str()).collect();
    assert_eq!(crumb_names, ["", "docs (ann)", "a.txt"]);
    let editable = w
        .cloud
        .files()
        .resolve(bob, &path(&["docs (cat)"]))
        .await
        .unwrap();
    assert_eq!(editable.permissions, Permissions::EDITOR);
}

#[sqlx::test]
async fn trashed_ancestors_expire_expired_shares_and_hide_everything(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let ar = root_id(&w, ann).await;
    let outer = dir(&w, ann, ar, "outer").await.node.id;
    let inner = dir(&w, ann, outer, "inner").await.node.id;
    let f = file(&w, ann, inner, "secret.txt", "x").await.node.id;
    share_with(&w, ann, inner, bob, Permissions::READ).await;
    assert_eq!(w.cloud.files().shared_with(bob).await.unwrap().len(), 1);
    assert_eq!(
        w.cloud
            .files()
            .search(bob, "secret", 10)
            .await
            .unwrap()
            .len(),
        1
    );
    w.cloud.files().set_starred(bob, f, true).await.unwrap();
    assert_eq!(w.cloud.files().starred(bob).await.unwrap().len(), 1);

    w.cloud.files().trash(ann, outer).await.unwrap();
    assert!(w.cloud.files().shared_with(bob).await.unwrap().is_empty());
    assert!(
        w.cloud
            .files()
            .search(bob, "secret", 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(w.cloud.files().starred(bob).await.unwrap().is_empty());
    assert!(matches!(
        w.cloud.files().find(bob, f).await,
        Err(Error::NotFound)
    ));
    w.cloud.files().restore(ann, outer).await.unwrap();
    assert!(w.cloud.files().find(bob, f).await.is_ok());

    sqlx::query("UPDATE shares SET expires_at = 1")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(w.cloud.files().shared_with(bob).await.unwrap().is_empty());
    assert!(matches!(
        w.cloud.files().find(bob, f).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn group_shares_union_with_user_shares_and_groups_cannot_be_left(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let ar = root_id(&w, ann).await;
    let docs = dir(&w, ann, ar, "docs").await.node.id;
    let group = acloud_core::testing::groups::create(&w.cloud, "team")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[bob])
        .await
        .unwrap();
    w.cloud
        .shares()
        .create(
            ann,
            docs,
            Grantee::Group(group.id),
            terms(Permissions::READ),
        )
        .await
        .unwrap();
    assert_eq!(
        w.cloud.files().find(bob, docs).await.unwrap().permissions,
        Permissions::READ
    );
    assert!(matches!(
        w.cloud.files().trash(bob, docs).await,
        Err(Error::Forbidden)
    ));
    share_with(&w, ann, docs, bob, Permissions::from_bits(1 | 4)).await;
    assert_eq!(
        w.cloud
            .files()
            .find(bob, docs)
            .await
            .unwrap()
            .permissions
            .bits(),
        5
    );
    w.cloud.files().trash(bob, docs).await.unwrap();
    assert_eq!(
        w.cloud.files().find(bob, docs).await.unwrap().permissions,
        Permissions::READ
    );
    assert!(
        w.cloud
            .files()
            .find(ann, docs)
            .await
            .unwrap()
            .node
            .trashed_at
            .is_none()
    );
}

#[sqlx::test]
async fn receivers_move_across_owners_and_quota_is_the_new_owners(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let (ar, br) = (root_id(&w, ann).await, root_id(&w, bob).await);
    let shared = dir(&w, ann, ar, "shared").await.node.id;
    share_with(&w, ann, shared, bob, Permissions::EDITOR).await;
    let mine = dir(&w, bob, br, "mine").await.node.id;
    let f = file(&w, bob, mine, "f.txt", "12345").await.node.id;
    sqlx::query("UPDATE users SET quota_bytes = 4 WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let blocked = w
        .cloud
        .files()
        .relocate(bob, f, target(shared, "f.txt"))
        .await;
    assert!(matches!(blocked, Err(Error::QuotaExceeded)));
    sqlx::query("UPDATE users SET quota_bytes = NULL")
        .execute(&w.db)
        .await
        .unwrap();

    let moved = w
        .cloud
        .files()
        .relocate(bob, f, target(shared, "f.txt"))
        .await
        .unwrap();
    assert_eq!(moved.entry.node.owner_id, ann);
    assert_eq!(size(&w, ann, ar).await, 5);
    assert_eq!(size(&w, bob, br).await, 0);
    let created = file(&w, bob, shared, "new.txt", "xy").await;
    assert_eq!(created.node.owner_id, ann);
    let back = w
        .cloud
        .files()
        .relocate(bob, f, target(mine, "back.txt"))
        .await
        .unwrap();
    assert_eq!(back.entry.node.owner_id, bob);
    assert_eq!(w.cloud.files().usage(bob).await.unwrap().used, 5);
    assert!(matches!(
        w.cloud
            .files()
            .relocate(bob, shared, target(mine, "s"))
            .await,
        Err(Error::Forbidden)
    ));
}

#[sqlx::test]
async fn what_an_editor_takes_out_of_a_share_stays_in_the_bin_of_its_owner(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let (ar, br) = (root_id(&w, ann).await, root_id(&w, bob).await);
    let shared = dir(&w, ann, ar, "shared").await.node.id;
    let contracts = dir(&w, ann, shared, "contracts").await.node.id;
    let deed = file(&w, ann, contracts, "deed.txt", "first").await.node.id;
    file(&w, ann, contracts, "deed.txt", "second").await;
    let kept = history::versions(&w.cloud, ann, deed).await.unwrap().len();
    let cat = user(&w, "cat").await;
    share_with(&w, ann, contracts, cat, Permissions::READ).await;
    share_with(&w, ann, shared, bob, Permissions::EDITOR).await;

    let taken = w
        .cloud
        .files()
        .relocate(bob, contracts, target(br, "mine"))
        .await
        .unwrap();

    assert_ne!(taken.entry.node.id, contracts);
    assert_eq!(taken.entry.node.owner_id, bob);
    assert_eq!(names(&w, bob, taken.entry.node.id).await, ["deed.txt"]);
    assert!(names(&w, bob, shared).await.is_empty());
    let bin = w.cloud.files().trashed(ann).await.unwrap();
    assert!(bin.iter().any(|entry| entry.node.id == contracts));

    w.cloud.files().restore(ann, contracts).await.unwrap();

    let back = w.cloud.files().find(ann, deed).await.unwrap().node;
    assert_eq!(back.owner_id, ann);
    assert_eq!(
        history::versions(&w.cloud, ann, deed).await.unwrap().len(),
        kept
    );
    assert!(w.cloud.files().find(cat, contracts).await.is_ok());
}

async fn names(w: &World, person: i64, folder: i64) -> Vec<String> {
    let inside = w.cloud.files().children(person, folder).await.unwrap();
    inside.into_iter().map(|entry| entry.name).collect()
}

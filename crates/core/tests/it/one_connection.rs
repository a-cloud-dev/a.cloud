use acloud_base::{Actor, Ask, Ctx, Db, Error};
use acloud_core::iam::{self, Effect, Iam, Principal, RuleFields};
use acloud_files::blobs::{Blobs, StoredBlob};
use acloud_files::history::{activity, comment, comments, delete_comment, record};
use acloud_files::locks::{self, Spot};
use acloud_files::previews::{self, Previews, Size};
use acloud_files::properties::{self, Change as PropertyChange, Property};
use acloud_files::shares::{self, Change, Changes, Grantee, SharedWith, Terms};
use acloud_files::{
    Clash, Condition, Draft, Of, Permissions, Put, Relocation, Search, Target, To, View, Which,
    Within, versions,
};
use bytes::Bytes;
use sqlx::PgPool;

use crate::common::*;

const PASSWORD: &str = "a long enough secret";

struct Narrow {
    w: World,
    db: Db,
    gate: Iam,
    ann: i64,
    bob: i64,
    root: i64,
    docs: i64,
    node: i64,
}

async fn deny_a_group(w: &World, admin: i64, action: &str) {
    let group = acloud_core::testing::groups::create(&w.cloud, action)
        .await
        .unwrap()
        .id;
    let rule = RuleFields {
        name: action.to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec![action.to_owned()],
        principal: Some(Principal::Group(group)),
        scope: None,
        condition: iam::Condition::Always,
        enabled: true,
    };
    w.cloud
        .iam
        .create_rule(&w.cloud.by(admin), &rule)
        .await
        .unwrap();
}

async fn narrow(pool: PgPool) -> Narrow {
    let w = world(pool.clone());
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let admin = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(admin)
        .execute(&w.db)
        .await
        .unwrap();
    for action in ["files.node.delete", "files.share.link"] {
        deny_a_group(&w, admin, action).await;
    }
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let node = file(&w, ann, docs, "a.txt", "one").await.node.id;
    file(&w, ann, docs, "a.txt", "second").await;
    let (db, gate) = one_connection_and_gate(&pool).await;
    Narrow {
        w,
        db,
        gate,
        ann,
        bob,
        root,
        docs,
        node,
    }
}

impl Narrow {
    fn ctx(&self, actor: Actor) -> Ctx<'_> {
        Ctx {
            actor,
            ..Ctx::person(self.ann, &self.gate)
        }
    }

    async fn blob(&self, text: &'static str) -> StoredBlob {
        let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(text))]);
        let blobs = &self.w.cloud.blobs;
        blobs.store(body, None, ()).await.unwrap().0
    }

    async fn put(&self, to: To<'_>, text: &'static str) -> i64 {
        let blob = self.blob(text).await;
        let put = Put {
            to,
            blob: &blob,
            mtime: None,
            checksum: None,
            condition: Condition::None,
            draft: None,
        };
        let mut tx = self.db.begin();
        let ctx = self.ctx(Actor::Person(self.ann));
        let written = acloud_files::put(&mut tx, &ctx, &put).await.unwrap();
        tx.commit().await.unwrap();
        written.entry.node.id
    }
}

macro_rules! commit {
    ($s:expr, |$tx:ident| $work:expr) => {{
        let mut held = $s.db.begin();
        let $tx = &mut held;
        let done = $work.await.unwrap();
        held.commit().await.unwrap();
        done
    }};
}

#[sqlx::test]
async fn every_listing_is_read_over_the_connection_of_the_caller(pool: PgPool) {
    let s = narrow(pool).await;
    let ctx = s.ctx(Actor::Person(s.ann));
    let search = Search {
        text: "a",
        within: Within::Everything,
        is_dir: None,
        types: &[],
    };
    let mut tx = s.db.begin();
    let c = tx.conn().await.unwrap();
    let sorted = View {
        is_descending: true,
        ..View::default()
    };

    for of in [
        Of::Folder(s.docs),
        Of::Recent,
        Of::Starred,
        Of::Shared,
        Of::Trashed,
        Of::Matching(&search),
    ] {
        for view in [&View::default(), &sorted] {
            let page = acloud_files::list(c, &ctx, of, view, &Ask::first(50)).await;
            page.unwrap();
            acloud_files::select(c, &ctx, of, view).await.unwrap();
        }
    }
    let ids = [s.docs, s.node];
    let way = path(&["docs", "a.txt"]);
    let by_id = acloud_files::find(c, &ctx, Which::Ids(&ids)).await.unwrap();
    let by_path = acloud_files::find(c, &ctx, Which::Path(&way)).await;
    assert_eq!((by_id.len(), by_path.unwrap().len()), (2, 1));
    assert_eq!(acloud_files::paths(c, &ctx, &ids).await.unwrap().len(), 2);
    let counts = acloud_files::counts(c, &ctx, &[s.docs]).await.unwrap();
    assert_eq!(counts[&s.docs].files, 1);
    let readers = acloud_files::readers(c, &ctx, s.node, &[s.ann, s.bob]).await;
    assert_eq!(readers.unwrap(), [s.ann]);
    acloud_files::room(c, &ctx, s.docs).await.unwrap();
    acloud_files::usage(c, &[s.ann]).await.unwrap();
    let full = acloud_files::no_room(c, &ctx, s.docs).await.unwrap();
    assert!(matches!(full, Error::QuotaExceeded));
}

#[sqlx::test]
async fn all_about_a_file_is_read_over_the_connection_of_the_caller(pool: PgPool) {
    let s = narrow(pool).await;
    let ctx = s.ctx(Actor::Person(s.ann));
    let mut tx = s.db.begin();
    let c = tx.conn().await.unwrap();

    let old = versions::list(c, &ctx, versions::Of::Node(s.node))
        .await
        .unwrap();
    versions::list(c, &ctx, versions::Of::Ids(&[old[0].id]))
        .await
        .unwrap();
    activity(c, &ctx, s.node).await.unwrap();
    comments(c, &ctx, s.node).await.unwrap();
    for of in [
        shares::Of::Ids(&[]),
        shares::Of::Nodes(&[s.node]),
        shares::Of::Given,
    ] {
        shares::list(c, &ctx, of).await.unwrap();
    }
    locks::list(c, &[s.node]).await.unwrap();
    locks::applying(c, &[(Spot::Node(s.node), "none".to_owned())])
        .await
        .unwrap();
    locks::require_free(c, &ctx, &[Spot::Tree(s.docs)])
        .await
        .unwrap();
    properties::list(c, &ctx, &[s.node]).await.unwrap();
    let shown = previews::show(c, s.node, "none", Size::Small).await;
    assert_eq!(shown.unwrap(), None);
}

#[sqlx::test]
async fn files_are_written_over_one_connection(pool: PgPool) {
    let s = narrow(pool).await;
    let ctx = s.ctx(Actor::Person(s.ann));
    let place = |clash| To::Folder {
        id: s.docs,
        name: "b.txt",
        clash,
    };
    let made = s.put(place(Clash::Refuse), "new").await;
    let beside = s.put(place(Clash::Rename), "beside").await;
    assert_ne!(made, beside);
    assert_eq!(s.put(To::File(made), "newer").await, made);

    let ways = [path(&["x", "y"])];
    commit!(s, |tx| acloud_files::create_folders(
        tx,
        &ctx,
        s.root,
        &ways,
        Clash::Reuse
    ));
    let target = Target {
        folder: s.root,
        name: None,
        is_overwrite: false,
    };
    for (id, how) in [(made, Relocation::Copy), (beside, Relocation::Move)] {
        commit!(s, |tx| acloud_files::relocate(
            tx,
            &ctx,
            &[id],
            &target,
            how
        ));
    }
    commit!(s, |tx| acloud_files::touch(tx, &ctx, &[made], 7));
    for is_starred in [true, false] {
        commit!(s, |tx| acloud_files::set_my_stars(
            tx,
            &ctx,
            &[made],
            is_starred
        ));
    }
    let mut tx = s.db.begin();
    let live = acloud_files::purge(&mut tx, &ctx, &[made]).await;
    assert!(matches!(live, Err(Error::NotFound)));
    drop(tx);
    commit!(s, |tx| acloud_files::trash(tx, &ctx, &[made, beside]));
    commit!(s, |tx| acloud_files::restore(tx, &ctx, &[made]));
    commit!(s, |tx| acloud_files::purge(tx, &ctx, &[beside]));
    commit!(s, |tx| acloud_files::trash(tx, &ctx, &[made]));
    commit!(s, |tx| acloud_files::empty_my_trash(tx, &ctx));

    let mut c = s.db.connection().await.unwrap();
    let left = acloud_files::find(&mut c, &ctx, Which::Ids(&[made, beside])).await;
    assert!(left.unwrap().is_empty());
}

#[sqlx::test]
async fn all_about_a_file_is_written_over_one_connection(pool: PgPool) {
    let s = narrow(pool).await;
    let ctx = s.ctx(Actor::Person(s.ann));
    let blob = s.blob("a draft").await;
    let draft = Put {
        to: To::File(s.node),
        blob: &blob,
        mtime: None,
        checksum: None,
        condition: Condition::None,
        draft: Some(Draft {
            is_checkpoint: true,
            window_seconds: 60,
        }),
    };
    commit!(s, |tx| acloud_files::put(tx, &ctx, &draft));
    let old = {
        let mut c = s.db.connection().await.unwrap();
        let old = versions::list(&mut c, &ctx, versions::Of::Node(s.node)).await;
        old.unwrap()
    };
    let entry = commit!(s, |tx| versions::restore(tx, &ctx, old[0].id));
    let painted = Previews {
        small: b"s".to_vec(),
        large: b"l".to_vec(),
    };
    commit!(s, |tx| previews::keep(
        tx,
        s.node,
        &entry.node.etag,
        &painted
    ));
    let said = commit!(s, |tx| comment(tx, &ctx, s.node, "x"));
    commit!(s, |tx| delete_comment(tx, &ctx, s.node, said.id));
    let named = [PropertyChange::Set(Property {
        namespace: "urn:x".to_owned(),
        name: "a".to_owned(),
        value: "1".to_owned(),
    })];
    commit!(s, |tx| properties::change(tx, &ctx, s.node, &named));

    let mut tx = s.db.begin();
    let c = tx.conn().await.unwrap();
    record(c, s.node, s.ann, "updated", None).await.unwrap();
    assert_eq!(activity(c, &ctx, s.node).await.unwrap()[0].kind, "updated");
}

#[sqlx::test]
async fn shares_are_made_and_ended_over_one_connection(pool: PgPool) {
    let s = narrow(pool).await;
    let ctx = s.ctx(Actor::Person(s.ann));
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let with = [Grantee::Person(s.bob), Grantee::Link];
    let made = commit!(s, |tx| shares::share(tx, &ctx, &[s.docs], &with, &terms));
    let ids: Vec<i64> = made.iter().map(|share| share.id).collect();
    let changes = Changes {
        permissions: Some(Permissions::READ),
        expires_at: Change::Keep,
        password: Change::Keep,
    };
    commit!(s, |tx| shares::change(tx, &ctx, &ids, &changes));
    commit!(s, |tx| shares::unshare(tx, &ctx, &ids));
    assert_eq!(commit!(s, |tx| shares::sweep(tx)), 0);
}

#[sqlx::test]
async fn a_link_is_opened_and_read_over_one_connection(pool: PgPool) {
    let s = narrow(pool).await;
    let ctx = s.ctx(Actor::Person(s.ann));
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: Some(PASSWORD),
    };
    let made = commit!(s, |tx| shares::share(
        tx,
        &ctx,
        &[s.docs],
        &[Grantee::Link],
        &terms
    ));
    let SharedWith::Link { token, .. } = &made[0].with else {
        panic!("not a link: {made:?}");
    };

    let opened = shares::unlock_link(&s.db, &s.gate, token, PASSWORD, "client").await;
    assert_eq!(opened.unwrap().id, made[0].id);
    let mut tx = s.db.begin();
    let c = tx.conn().await.unwrap();
    let link = shares::link(c, &s.gate, token).await.unwrap();
    let guest = s.ctx(Actor::Link(link.id));
    let way = path(&["a.txt"]);
    for which in [Which::Ids(&[s.node]), Which::Path(&way)] {
        let found = acloud_files::find(c, &guest, which).await.unwrap();
        assert_eq!(found[0].node.id, s.node);
    }
    let inside = Of::Folder(s.docs);
    let page = acloud_files::list(c, &guest, inside, &View::default(), &Ask::first(50)).await;
    assert_eq!(page.unwrap().items.len(), 1);
    let paths = acloud_files::paths(c, &guest, &[s.node]).await.unwrap();
    assert_eq!(paths.len(), 1);
}

#[sqlx::test]
async fn contents_are_stored_and_swept_over_one_connection(pool: PgPool) {
    let (db, _) = one_connection_and_gate(&pool).await;
    let folder = tempfile::tempdir().unwrap();
    let blobs = Blobs::open(db, folder.path(), None).unwrap();
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("x"))]);
    blobs.store(body, None, ()).await.unwrap();
    assert_eq!(blobs.sweep().await.unwrap(), 0);
}

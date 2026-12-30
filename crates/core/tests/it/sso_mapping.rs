use std::time::{Duration, Instant};

use acloud_base::rights::{WITHDRAWN_WITHIN, noting_rights};
use acloud_core::Cloud;
use acloud_core::identity::Resolution;
use acloud_core::testing::rights::mute_notifications;
use acloud_core::users::UserUpdate;
use sqlx::PgPool;

use crate::common::{World, user, world};
use crate::sso::{claims, provider, resolve};

const LOOK: Duration = Duration::from_millis(50);

#[sqlx::test]
async fn claims_map_to_name_quota_admin_and_groups_including_removal(db: PgPool) {
    let w = world(db);
    let root = user(&w, "root").await;
    w.cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            root,
            &UserUpdate {
                display_name: "Root".to_owned(),
                email: None,
                is_admin: true,
                is_disabled: false,
                quota_bytes: None,
            },
        )
        .await
        .unwrap();
    let manual = acloud_core::testing::groups::create(&w.cloud, "manual")
        .await
        .unwrap();
    let p = provider(&w, |f| {
        f.auto_create = true;
        f.sync_groups = true;
        f.claim_groups = Some("groups".to_owned());
        f.claim_admin = Some("groups".to_owned());
        f.admin_values = vec!["admins".to_owned()];
    })
    .await;
    let mut c = claims("g1", Some("g@example.test"), true);
    c.groups = Some(vec!["/staff".to_owned(), "admins".to_owned()]);
    c.is_admin = Some(true);
    c.quota_bytes = Some(5000);
    let Resolution::SignedIn { user, .. } = resolve(&w, &p, &c, None).await else {
        panic!()
    };
    assert!(user.is_admin);
    assert_eq!(user.quota_bytes, Some(5000));
    assert_eq!(user.display_name, "Name g1");
    acloud_core::testing::groups::set_members(&w.cloud, manual.id, &[user.id])
        .await
        .unwrap();
    let person = user.id;
    let names = |w: &World| {
        let db = w.db.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT g.name FROM groups g JOIN group_members m ON m.group_id = g.id WHERE m.user_id = $1 ORDER BY g.name",
            )
            .bind(person)
            .fetch_all(&db)
            .await
            .unwrap()
        }
    };
    assert_eq!(names(&w).await, vec!["admins", "manual", "staff"]);

    c.groups = Some(vec!["ops".to_owned()]);
    c.is_admin = Some(false);
    let Resolution::SignedIn { user: after, .. } = resolve(&w, &p, &c, None).await else {
        panic!()
    };
    assert!(!after.is_admin);
    assert_eq!(names(&w).await, vec!["manual", "ops"]);
}

#[sqlx::test]
async fn the_last_way_to_sign_in_cannot_be_unlinked_and_sso_only_keeps_an_admin(db: PgPool) {
    let w = world(db);
    let p = provider(&w, |f| f.auto_create = true).await;
    let Resolution::SignedIn { user, .. } =
        resolve(&w, &p, &claims("solo", None, false), None).await
    else {
        panic!()
    };
    let identity = w
        .cloud
        .identity
        .links
        .list(user.id)
        .await
        .unwrap()
        .remove(0);
    assert!(
        w.cloud
            .identity
            .links
            .unlink(user.id, identity.id)
            .await
            .is_err()
    );

    assert!(w.cloud.identity.policy.set_sso_only(true).await.is_err());
    let admin = user_admin(&w).await;
    w.cloud.identity.policy.set_sso_only(true).await.unwrap();
    assert!(w.cloud.identity.policy.is_sso_only().await.unwrap());
    let _ = admin;
}

async fn user_admin(w: &World) -> i64 {
    let id = user(w, "admin").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    id
}

#[sqlx::test]
async fn an_sso_account_with_the_name_of_a_deleted_account_gets_none_of_its_shares(db: PgPool) {
    let w = world(db);
    let owner = user(&w, "owner").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(owner)
        .execute(&w.db)
        .await
        .unwrap();
    let old = user(&w, "ann").await;
    let root = crate::common::root_id(&w, owner).await;
    let docs = crate::common::dir(&w, owner, root, "docs").await.node.id;
    crate::common::share_with(&w, owner, docs, old, acloud_files::Permissions::EDITOR).await;
    assert!(w.cloud.files().find(old, docs).await.is_ok());
    w.cloud
        .users
        .delete(&acloud_core::iam::By::System("test"), old)
        .await
        .unwrap();
    let p = provider(&w, |f| f.auto_create = true).await;

    let mut c = claims("ann-sub", Some("ann@example.test"), true);
    c.username = Some("ann".to_owned());
    let Resolution::SignedIn {
        user: fresh,
        created,
        ..
    } = resolve(&w, &p, &c, None).await
    else {
        panic!()
    };

    assert!(created);
    assert_eq!(fresh.username, "ann");
    assert_ne!(fresh.id, old);
    assert!(matches!(
        w.cloud.files().find(fresh.id, docs).await,
        Err(acloud_base::Error::NotFound)
    ));
    let shared: i64 =
        sqlx::query_scalar("SELECT count(*) FROM shares WHERE user_id = $1 OR user_id = $2")
            .bind(fresh.id)
            .bind(old)
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(shared, 0);
}

async fn is_admin_at(cloud: &Cloud, secret: &str) -> Option<bool> {
    let signed_in = cloud.tokens.authenticate("boss", secret, "203.0.113.7");
    signed_in.await.ok().map(|user| user.is_admin)
}

#[sqlx::test]
async fn a_role_from_the_sign_in_provider_is_in_force_on_a_second_server_in_time(db: PgPool) {
    let w = world(db.clone());
    user_admin(&w).await;
    let p = provider(&w, |form| form.auto_create = true).await;
    let mut c = claims("boss", None, false);
    c.is_admin = Some(true);
    let Resolution::SignedIn { user: boss, .. } = resolve(&w, &p, &c, None).await else {
        panic!()
    };
    let (_, secret) = w.cloud.tokens.issue(boss.id, "phone").await.unwrap();
    mute_notifications(&db).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let second = Cloud::with_options(db.clone(), data.path(), None, None).unwrap();
    let rights = second.rights();
    while rights.leased_revision().is_none() {
        tokio::time::sleep(LOOK).await;
    }

    for role in [false, true] {
        assert_eq!(is_admin_at(&second, &secret).await, Some(!role));
        let before = rights.leased_revision();
        c.is_admin = Some(role);
        let changed = Instant::now();
        let (_, raise) = noting_rights(resolve(&w, &p, &c, None)).await;
        assert!(raise.is_some(), "the role raises the state of rights");
        while rights.leased_revision() <= before
            || is_admin_at(&second, &secret).await != Some(role)
        {
            assert!(changed.elapsed() < WITHDRAWN_WITHIN);
            tokio::time::sleep(LOOK).await;
        }
    }
}

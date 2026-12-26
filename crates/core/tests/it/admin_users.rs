use acloud_base::Error;
use acloud_core::users::UserFilter;
use acloud_core::users::import::parse;
use acloud_core::users::invitations::NewInvitation;
use sqlx::PgPool;

use crate::common::*;

#[sqlx::test]
async fn the_filters_narrow_the_list_by_role_status_group_and_second_factor(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let cid = user(&w, "cid").await;
    let staff = w.cloud.groups.create("staff").await.unwrap();
    w.cloud
        .groups
        .set_members(staff.id, &[ann, bob])
        .await
        .unwrap();
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(cid)
        .execute(&w.db)
        .await
        .unwrap();
    let change = w.cloud.users.find(bob).await.unwrap();
    w.cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            bob,
            &acloud_core::users::UserUpdate {
                display_name: change.display_name,
                email: change.email,
                is_admin: false,
                is_disabled: true,
                quota_bytes: None,
            },
        )
        .await
        .unwrap();
    let names = |found: Vec<acloud_core::users::User>| {
        found.into_iter().map(|u| u.username).collect::<Vec<_>>()
    };
    let all = UserFilter::default();
    assert_eq!(
        names(w.cloud.users.filtered(&all, 50, 0).await.unwrap()).len(),
        3
    );
    let in_staff = UserFilter {
        group: Some(staff.id),
        ..UserFilter::default()
    };
    assert_eq!(
        names(w.cloud.users.filtered(&in_staff, 50, 0).await.unwrap()),
        ["ann", "bob"]
    );
    let off = UserFilter {
        disabled: Some(true),
        ..UserFilter::default()
    };
    assert_eq!(
        names(w.cloud.users.filtered(&off, 50, 0).await.unwrap()),
        ["bob"]
    );
    let both = UserFilter {
        disabled: Some(false),
        group: Some(staff.id),
        ..UserFilter::default()
    };
    assert_eq!(
        names(w.cloud.users.filtered(&both, 50, 0).await.unwrap()),
        ["ann"]
    );
    let plain = UserFilter {
        second_factor: Some(false),
        search: "ci".into(),
        ..UserFilter::default()
    };
    assert_eq!(
        names(w.cloud.users.filtered(&plain, 50, 0).await.unwrap()),
        ["cid"]
    );
    let admins = UserFilter {
        admin: Some(true),
        ..UserFilter::default()
    };
    assert_eq!(
        names(w.cloud.users.filtered(&admins, 50, 0).await.unwrap()),
        ["cid"]
    );
    let with = UserFilter {
        second_factor: Some(true),
        ..UserFilter::default()
    };
    assert!(
        w.cloud
            .users
            .filtered(&with, 50, 0)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn a_person_moves_between_groups_in_one_step(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let a = w.cloud.groups.create("a").await.unwrap();
    let b = w.cloud.groups.create("b").await.unwrap();
    w.cloud.groups.set_for_user(ann, &[a.id]).await.unwrap();
    w.cloud
        .groups
        .set_for_user(ann, &[b.id, 9999])
        .await
        .unwrap();
    let now: Vec<_> = w
        .cloud
        .groups
        .of_user(ann)
        .await
        .unwrap()
        .into_iter()
        .map(|g| g.name)
        .collect();
    assert_eq!(now, ["b"]);
}

#[sqlx::test]
async fn the_import_previews_every_problem_before_it_creates_anything(db: PgPool) {
    let w = world(db);
    user(&w, "taken").await;
    w.cloud.groups.create("Staff").await.unwrap();
    let text = "username,displayName,email,groups,quotaGB,password\n\
                ann,Ann A,ann@example.org,staff,2,a-long-enough-password\n\
                taken,T,,,,\n\
                bad name,B,,,,\n\
                dup,D,not-an-email,nogroup,x,short\n\
                ann,Again,,,,\n";
    let rows = parse(text).unwrap();
    let preview = w
        .cloud
        .users
        .import(
            &acloud_core::iam::By::System("test"),
            rows.clone(),
            true,
            false,
        )
        .await
        .unwrap();
    assert!(preview.iter().all(|outcome| !outcome.created));
    let codes = |i: usize| {
        preview[i]
            .row
            .problems
            .iter()
            .map(|p| p.code)
            .collect::<Vec<_>>()
    };
    assert!(codes(0).is_empty());
    assert_eq!(codes(1), ["exists"]);
    assert_eq!(codes(2), ["invalid_username"]);
    assert_eq!(
        codes(3),
        [
            "invalid_quota",
            "invalid_email",
            "invalid_password",
            "unknown_group"
        ]
    );
    assert_eq!(codes(4), ["duplicate"]);
    assert_eq!(w.cloud.users.count().await.unwrap(), 1);

    let all_or_nothing = w
        .cloud
        .users
        .import(
            &acloud_core::iam::By::System("test"),
            rows.clone(),
            false,
            true,
        )
        .await
        .unwrap();
    assert!(all_or_nothing.iter().all(|outcome| !outcome.created));
    assert_eq!(w.cloud.users.count().await.unwrap(), 1);

    let done = w
        .cloud
        .users
        .import(&acloud_core::iam::By::System("test"), rows, false, false)
        .await
        .unwrap();
    assert!(done[0].created && done[0].generated_password.is_none());
    assert!(!done[1].created);
    assert_eq!(w.cloud.users.count().await.unwrap(), 2);
    let ann = w.cloud.users.find_by_username("ann").await.unwrap();
    assert_eq!(w.cloud.groups.of_user(ann.id).await.unwrap().len(), 1);
    assert_eq!(ann.quota_bytes, Some(2_000_000_000));
}

#[sqlx::test]
async fn imported_people_without_a_password_get_a_generated_one_that_works(db: PgPool) {
    let w = world(db);
    let rows = parse("username\nnew.person\n").unwrap();
    let done = w
        .cloud
        .users
        .import(&acloud_core::iam::By::System("test"), rows, false, false)
        .await
        .unwrap();
    let password = done[0].generated_password.clone().unwrap();
    assert!(password.len() >= 16);
    w.cloud
        .users
        .verify_password("new.person", &password)
        .await
        .unwrap();
}

#[sqlx::test]
async fn an_invitation_works_once_and_never_after_expiry_or_revocation(db: PgPool) {
    let w = world(db);
    let admin = user(&w, "root").await;
    let staff = w.cloud.groups.create("staff").await.unwrap();
    let new = NewInvitation {
        email: "eve@example.org".into(),
        display_name: "Eve".into(),
        group_ids: vec![staff.id],
        quota_bytes: Some(5),
        valid_days: 7,
    };
    let (invitation, token) = w
        .cloud
        .users
        .invite(&acloud_core::iam::By::System("test"), admin, &new)
        .await
        .unwrap();
    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT token_hash FROM user_invitations WHERE id = $1")
            .bind(invitation.id)
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains(&token));
    assert_eq!(
        w.cloud.users.open_invitation(&token).await.unwrap().email,
        "eve@example.org"
    );
    assert!(matches!(
        w.cloud.users.open_invitation("nope").await,
        Err(Error::NotFound)
    ));

    let user = w
        .cloud
        .users
        .accept_invitation(&token, "eve", "a-long-enough-password")
        .await
        .unwrap();
    assert_eq!(user.email.as_deref(), Some("eve@example.org"));
    assert_eq!(user.quota_bytes, Some(5));
    assert_eq!(w.cloud.groups.of_user(user.id).await.unwrap().len(), 1);
    assert!(matches!(
        w.cloud
            .users
            .accept_invitation(&token, "eve2", "a-long-enough-password")
            .await,
        Err(Error::NotFound)
    ));
    assert!(
        w.cloud
            .users
            .pending_invitations()
            .await
            .unwrap()
            .is_empty()
    );

    let (second, other) = w
        .cloud
        .users
        .invite(
            &acloud_core::iam::By::System("test"),
            admin,
            &NewInvitation {
                email: "fay@example.org".into(),
                ..new.clone()
            },
        )
        .await
        .unwrap();
    w.cloud
        .users
        .revoke_invitation(&acloud_core::iam::By::System("test"), second.id)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud
            .users
            .accept_invitation(&other, "fay", "a-long-enough-password")
            .await,
        Err(Error::NotFound)
    ));

    let (third, late) = w
        .cloud
        .users
        .invite(
            &acloud_core::iam::By::System("test"),
            admin,
            &NewInvitation {
                email: "gus@example.org".into(),
                ..new.clone()
            },
        )
        .await
        .unwrap();
    sqlx::query("UPDATE user_invitations SET expires_at = 1 WHERE id = $1")
        .bind(third.id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud
            .users
            .accept_invitation(&late, "gus", "a-long-enough-password")
            .await,
        Err(Error::NotFound)
    ));
    assert!(
        w.cloud
            .users
            .invite(
                &acloud_core::iam::By::System("test"),
                admin,
                &NewInvitation {
                    valid_days: 31,
                    ..new.clone()
                }
            )
            .await
            .is_err()
    );
    assert!(
        w.cloud
            .users
            .invite(
                &acloud_core::iam::By::System("test"),
                admin,
                &NewInvitation {
                    email: "eve@example.org".into(),
                    ..new
                }
            )
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn a_taken_username_keeps_the_invitation_usable(db: PgPool) {
    let w = world(db);
    let admin = user(&w, "root").await;
    let new = NewInvitation {
        email: "hal@example.org".into(),
        display_name: String::new(),
        group_ids: vec![],
        quota_bytes: None,
        valid_days: 1,
    };
    let (_, token) = w
        .cloud
        .users
        .invite(&acloud_core::iam::By::System("test"), admin, &new)
        .await
        .unwrap();
    assert!(
        w.cloud
            .users
            .accept_invitation(&token, "root", "a-long-enough-password")
            .await
            .is_err()
    );
    w.cloud
        .users
        .accept_invitation(&token, "hal", "a-long-enough-password")
        .await
        .unwrap();
}

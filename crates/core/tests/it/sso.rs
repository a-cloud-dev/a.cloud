use acloud_core::identity::{Denial, Provider, ProviderForm, Resolution, SecretChange, SsoClaims};
use sqlx::PgPool;

use crate::common::{World, user, world};

const ISSUER: &str = "https://idp.example.test/realms/main";

pub fn form(slug: &str) -> ProviderForm {
    ProviderForm {
        slug: slug.to_owned(),
        label: "Company".to_owned(),
        issuer: ISSUER.to_owned(),
        client_id: "acloud".to_owned(),
        scopes: "openid profile email".to_owned(),
        is_enabled: true,
        auto_create: false,
        link_by_verified_email: false,
        allowed_domains: vec![],
        allowed_groups: vec![],
        claim_username: String::new(),
        claim_display_name: String::new(),
        claim_email: String::new(),
        claim_quota: None,
        claim_groups: None,
        claim_admin: None,
        admin_values: vec![],
        sync_groups: false,
        provider_handles_second_factor: false,
    }
}

pub async fn provider(w: &World, change: impl FnOnce(&mut ProviderForm)) -> Provider {
    let mut form = form("main");
    change(&mut form);
    w.cloud
        .identity
        .providers
        .create(&form, Some("sealed"))
        .await
        .unwrap()
}

pub fn claims(subject: &str, email: Option<&str>, verified: bool) -> SsoClaims {
    SsoClaims {
        issuer: ISSUER.to_owned(),
        subject: subject.to_owned(),
        username: Some(subject.to_owned()),
        display_name: Some(format!("Name {subject}")),
        email: email.map(str::to_owned),
        email_verified: verified,
        ..SsoClaims::default()
    }
}

pub async fn resolve(w: &World, p: &Provider, c: &SsoClaims, confirmed: Option<i64>) -> Resolution {
    w.cloud
        .identity
        .links
        .resolve(p, c, confirmed)
        .await
        .unwrap()
}

async fn set_email(w: &World, id: i64, email: &str) {
    sqlx::query("UPDATE users SET email = $2, email_confirmed = TRUE WHERE id = $1")
        .bind(id)
        .bind(email)
        .execute(&w.db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn providers_validate_normalize_and_keep_the_secret_unless_told(db: PgPool) {
    let w = world(db);
    let p = provider(&w, |f| f.allowed_domains = vec!["@Example.TEST".to_owned()]).await;
    assert_eq!(p.allowed_domains, vec!["example.test"]);
    assert_eq!(p.claim_email, "email");
    assert!(!format!("{p:?}").contains("sealed"));
    let kept = w
        .cloud
        .identity
        .providers
        .update(p.id, &form("main"), SecretChange::Keep)
        .await
        .unwrap();
    assert_eq!(kept.client_secret_sealed.as_deref(), Some("sealed"));
    let cleared = w
        .cloud
        .identity
        .providers
        .update(p.id, &form("main"), SecretChange::Clear)
        .await
        .unwrap();
    assert_eq!(cleared.client_secret_sealed, None);

    let mut bad = form("Bad Slug!");
    assert!(w.cloud.identity.providers.create(&bad, None).await.is_err());
    bad = form("ok");
    bad.scopes = "profile".to_owned();
    assert!(w.cloud.identity.providers.create(&bad, None).await.is_err());
    assert!(
        w.cloud
            .identity
            .providers
            .create(&form("main"), None)
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn an_unverified_email_never_links_or_creates_an_account(db: PgPool) {
    let w = world(db);
    let victim = user(&w, "victim").await;
    set_email(&w, victim, "victim@example.test").await;
    let p = provider(&w, |f| {
        f.link_by_verified_email = true;
        f.auto_create = true;
    })
    .await;

    let attack = claims("attacker-sub", Some("Victim@Example.test"), false);
    let outcome = resolve(&w, &p, &attack, None).await;

    assert!(
        matches!(outcome, Resolution::Denied(Denial::EmailUnverified)),
        "{outcome:?}"
    );
    assert!(
        w.cloud
            .identity
            .links
            .list(victim)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(w.cloud.users.count().await.unwrap(), 1);
}

#[sqlx::test]
async fn a_verified_email_alone_asks_for_confirmation_unless_the_admin_allows_linking(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    set_email(&w, ann, "ann@example.test").await;
    let strict = provider(&w, |_| {}).await;
    let c = claims("ann-sub", Some("ann@example.test"), true);

    let outcome = resolve(&w, &strict, &c, None).await;
    assert!(matches!(outcome, Resolution::LinkRequired { user_id } if user_id == ann));
    assert!(w.cloud.identity.links.list(ann).await.unwrap().is_empty());

    let confirmed = resolve(&w, &strict, &c, Some(ann)).await;
    assert!(matches!(
        confirmed,
        Resolution::SignedIn { linked: true, .. }
    ));
    assert_eq!(w.cloud.identity.links.list(ann).await.unwrap().len(), 1);
    let again = resolve(&w, &strict, &c, None).await;
    assert!(matches!(
        again,
        Resolution::SignedIn {
            linked: false,
            created: false,
            ..
        }
    ));
}

#[sqlx::test]
async fn the_admin_setting_links_by_verified_email_but_never_into_an_administrator(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    set_email(&w, ann, "ann@example.test").await;
    let boss = user(&w, "boss").await;
    set_email(&w, boss, "boss@example.test").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(boss)
        .execute(&w.db)
        .await
        .unwrap();
    let p = provider(&w, |f| f.link_by_verified_email = true).await;

    let linked = resolve(&w, &p, &claims("a", Some("ann@example.test"), true), None).await;
    assert!(matches!(linked, Resolution::SignedIn { linked: true, .. }));
    let admin = resolve(&w, &p, &claims("b", Some("boss@example.test"), true), None).await;
    assert!(matches!(admin, Resolution::LinkRequired { .. }));
}

#[sqlx::test]
async fn accounts_are_created_without_a_password_and_only_when_allowed(db: PgPool) {
    let w = world(db);
    let closed = provider(&w, |_| {}).await;
    let nobody = resolve(
        &w,
        &closed,
        &claims("x", Some("x@example.test"), true),
        None,
    )
    .await;
    assert!(matches!(nobody, Resolution::Denied(Denial::NoAccount)));
    w.cloud
        .identity
        .providers
        .update(
            closed.id,
            &ProviderForm {
                auto_create: true,
                ..form("main")
            },
            SecretChange::Keep,
        )
        .await
        .unwrap();
    let open = w.cloud.identity.providers.find(closed.id).await.unwrap();

    let first = resolve(
        &w,
        &open,
        &claims("new user!", Some("new@example.test"), true),
        None,
    )
    .await;
    let Resolution::SignedIn { user, created, .. } = first else {
        panic!("{first:?}")
    };
    assert!(created);
    assert_eq!(user.username, "new_user_");
    assert_eq!(user.email.as_deref(), Some("new@example.test"));
    assert!(!w.cloud.identity.links.has_password(user.id).await.unwrap());
    assert!(
        w.cloud
            .users
            .verify_password("new_user_", "")
            .await
            .is_err()
    );
    assert!(
        w.cloud
            .users
            .verify_password("new_user_", "!")
            .await
            .is_err()
    );
    w.cloud.files().root(user.id).await.unwrap();

    let clash = resolve(
        &w,
        &open,
        &claims("new user!", Some("other@example.test"), true),
        None,
    )
    .await;
    assert!(matches!(clash, Resolution::SignedIn { .. }));
    let second = resolve(&w, &open, &claims("other-sub", None, false), None).await;
    let Resolution::SignedIn { user: other, .. } = second else {
        panic!("{second:?}")
    };
    assert_eq!(other.email, None);
}

#[sqlx::test]
async fn domains_groups_and_disabled_accounts_are_refused(db: PgPool) {
    let w = world(db);
    let p = provider(&w, |f| {
        f.auto_create = true;
        f.allowed_domains = vec!["example.test".to_owned()];
        f.allowed_groups = vec!["staff".to_owned()];
        f.claim_groups = Some("groups".to_owned());
    })
    .await;
    let mut c = claims("s1", Some("s@example.test"), true);
    c.groups = Some(vec!["staff".to_owned()]);
    let Resolution::SignedIn { user, .. } = resolve(&w, &p, &c, None).await else {
        panic!()
    };

    let mut wrong_domain = c.clone();
    wrong_domain.email = Some("s@evil.test".to_owned());
    assert!(matches!(
        resolve(&w, &p, &wrong_domain, None).await,
        Resolution::Denied(Denial::DomainNotAllowed)
    ));
    let mut unverified = c.clone();
    unverified.email_verified = false;
    assert!(matches!(
        resolve(&w, &p, &unverified, None).await,
        Resolution::Denied(Denial::DomainNotAllowed)
    ));
    let mut outside = c.clone();
    outside.groups = Some(vec!["guests".to_owned()]);
    assert!(matches!(
        resolve(&w, &p, &outside, None).await,
        Resolution::Denied(Denial::GroupNotAllowed)
    ));

    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(user.id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        resolve(&w, &p, &c, None).await,
        Resolution::Denied(Denial::Disabled)
    ));
}

async fn blocked(db: &PgPool) {
    let waiting = "SELECT count(*) FROM pg_stat_activity
                   WHERE datname = current_database() AND wait_event_type = 'Lock'";
    while sqlx::query_scalar::<_, i64>(waiting)
        .fetch_one(db)
        .await
        .unwrap()
        == 0
    {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

#[sqlx::test]
async fn a_role_from_single_sign_on_does_not_undo_a_disable_made_meanwhile(db: PgPool) {
    let w = world(db);
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .unwrap();
    let ann = user(&w, "ann").await;
    let p = provider(&w, |_| {}).await;
    let mut claimed = claims("ann-sub", None, false);
    w.cloud
        .identity
        .links
        .link(ann, &p, &claimed)
        .await
        .unwrap();
    claimed.is_admin = Some(true);

    let mut disabling = w.db.begin().await.unwrap();
    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(ann)
        .execute(&mut *disabling)
        .await
        .unwrap();
    let (_, ()) = tokio::join!(resolve(&w, &p, &claimed, None), async {
        blocked(&w.db).await;
        disabling.commit().await.unwrap();
    });

    let after = w.cloud.users.find(ann).await.unwrap();
    assert!(after.is_disabled, "the disable was undone");
    assert!(after.is_admin);
}

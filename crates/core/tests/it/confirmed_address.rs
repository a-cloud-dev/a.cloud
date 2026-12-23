use acloud_core::identity::Resolution;
use acloud_core::users::{NewUser, UserUpdate};
use sqlx::PgPool;
use sqlx::migrate::Migrator;

use crate::common::{World, user, world};
use crate::sso::{claims, provider, resolve};

const COLLEAGUE: &str = "carol@example.org";
const PASSWORD: &str = "correct horse battery";

async fn claimer(world: &World) -> i64 {
    let id = user(world, "mallory").await;
    world
        .cloud
        .profiles
        .set_identity(id, "Mallory", Some(COLLEAGUE))
        .await
        .unwrap();
    id
}

fn carol() -> NewUser {
    NewUser {
        username: "carol".to_owned(),
        display_name: "Carol".to_owned(),
        email: Some(COLLEAGUE.to_owned()),
        password: PASSWORD.to_owned(),
        is_admin: false,
        quota_bytes: None,
    }
}

#[sqlx::test]
async fn a_claimed_address_does_not_catch_the_first_sign_in_of_its_owner(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let provider = provider(&world, |form| {
        form.link_by_verified_email = true;
        form.auto_create = true;
    })
    .await;

    let found = resolve(
        &world,
        &provider,
        &claims("carol", Some(COLLEAGUE), true),
        None,
    )
    .await;

    let Resolution::SignedIn { user, created, .. } = found else {
        panic!("not signed in: {found:?}");
    };
    assert_ne!(user.id, mallory);
    assert!(created);
}

#[sqlx::test]
async fn a_claimed_address_brings_no_invitation_to_the_claimer(db: PgPool) {
    let world = world(db);
    claimer(&world).await;

    let address = format!("mailto:{COLLEAGUE}");
    let before = world
        .cloud
        .calendars
        .user_for_address(&address)
        .await
        .unwrap();
    assert!(before.is_none());

    let owner = world.cloud.users.create(carol()).await.unwrap();
    let after = world
        .cloud
        .calendars
        .user_for_address(&address)
        .await
        .unwrap();
    assert_eq!(after.map(|user| user.id), Some(owner.id));
}

#[sqlx::test]
async fn a_claimed_address_signs_nobody_in(db: PgPool) {
    let world = world(db);
    claimer(&world).await;

    let outcome = world.cloud.users.verify_password(COLLEAGUE, PASSWORD).await;

    assert!(outcome.is_err());
}

async fn is_confirmed(world: &World, id: i64) -> bool {
    world.cloud.users.find(id).await.unwrap().email_confirmed
}

#[sqlx::test]
async fn only_an_administrator_makes_a_self_set_address_count_and_a_change_withdraws_it(
    db: PgPool,
) {
    let world = world(db);
    let mallory = claimer(&world).await;
    assert!(!is_confirmed(&world, mallory).await);
    assert!(
        world
            .cloud
            .users
            .list(COLLEAGUE, 10, 0)
            .await
            .unwrap()
            .is_empty()
    );

    world.cloud.users.confirm_email(mallory).await.unwrap();
    assert!(is_confirmed(&world, mallory).await);
    assert!(
        world
            .cloud
            .users
            .verify_password(COLLEAGUE, PASSWORD)
            .await
            .is_ok()
    );

    let profiles = &world.cloud.profiles;
    profiles
        .set_identity(mallory, "M", Some("Carol@Example.org"))
        .await
        .unwrap();
    assert!(is_confirmed(&world, mallory).await);
    profiles
        .set_identity(mallory, "M", Some("other@example.org"))
        .await
        .unwrap();
    assert!(!is_confirmed(&world, mallory).await);
}

#[sqlx::test]
async fn two_accounts_may_name_one_address_but_only_one_is_confirmed(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let carol = world.cloud.users.create(carol()).await.unwrap();

    assert!(carol.email_confirmed);
    assert!(world.cloud.users.confirm_email(mallory).await.is_err());
    assert!(!is_confirmed(&world, mallory).await);
}

#[sqlx::test]
async fn editing_the_rest_of_an_account_confirms_nothing(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let admin = NewUser {
        is_admin: true,
        email: None,
        ..carol()
    };
    world.cloud.users.create(admin).await.unwrap();
    let mut update = UserUpdate {
        display_name: "Still Mallory".to_owned(),
        email: Some(COLLEAGUE.to_owned()),
        is_admin: false,
        is_disabled: false,
        quota_bytes: None,
    };

    let kept = world.cloud.users.update(mallory, &update).await.unwrap();
    assert!(!kept.email_confirmed);

    update.email = Some("mallory@example.org".to_owned());
    let changed = world.cloud.users.update(mallory, &update).await.unwrap();
    assert!(changed.email_confirmed);
}

#[sqlx::test]
async fn a_verified_sign_in_confirms_the_address_it_vouches_for(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let provider = provider(&world, |_| {}).await;

    resolve(
        &world,
        &provider,
        &claims("m", Some(COLLEAGUE), false),
        Some(mallory),
    )
    .await;
    assert!(!is_confirmed(&world, mallory).await);

    resolve(
        &world,
        &provider,
        &claims("m", Some(COLLEAGUE), true),
        Some(mallory),
    )
    .await;
    assert!(is_confirmed(&world, mallory).await);
}

#[sqlx::test(migrations = false)]
async fn older_addresses_count_only_where_an_administrator_or_a_sign_in_can_be_shown(db: PgPool) {
    let all = sqlx::migrate!();
    let earlier = all
        .migrations
        .iter()
        .filter(|one| one.version < 1112)
        .cloned()
        .collect();
    Migrator {
        migrations: earlier,
        ..Migrator::DEFAULT
    }
    .run(&db)
    .await
    .unwrap();
    sqlx::raw_sql(
        "INSERT INTO users (username, display_name, password, email, created_at) VALUES
           ('own', 'Own', 'x', 'own@example.org', 100),
           ('invited', 'Invited', 'x', 'invited@example.org', 200),
           ('signed', 'Signed', 'x', 'signed@example.org', 300);
         INSERT INTO user_invitations (token_hash, email, created_at, expires_at, used_at)
           VALUES ('\\x01', 'Invited@example.org', 0, 999, 200);
         INSERT INTO identities (user_id, issuer, subject, email, created_at, last_login_at)
           SELECT id, 'https://idp.example.test', 's', 'signed@example.org', 0, 0 FROM users WHERE username = 'signed';",
    )
    .execute(&db)
    .await
    .unwrap();

    sqlx::migrate!().run(&db).await.unwrap();

    let confirmed: Vec<String> =
        sqlx::query_scalar("SELECT username FROM users WHERE email_confirmed ORDER BY username")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(confirmed, ["invited", "signed"]);
}
